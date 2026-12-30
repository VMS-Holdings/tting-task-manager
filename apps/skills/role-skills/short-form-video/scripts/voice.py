#!/usr/bin/env -S uv run --script
# /// script
# requires-python = ">=3.11,<3.13"
# dependencies = ["numpy", "soundfile", "mlx-audio", "mlx-whisper", "numba>=0.61"]
# ///
"""대본(script.json)을 한국어 내레이션으로 읽고, 그 소리에 맞춰 자막 · 장면 · 효과음의 시각을 건다. Apple Silicon 맥에서 돈다.

    uv run voice.py script.json --out <start.sh 로 만든 폴더>

script.json
    {"speaker": "sohee", "instruct": "밝고 자신 있게, 또박또박", "music": "bgm.mp3",
     "caption": {"size": 92, "ink": "#ffffff", "accent": "#ffd029", "edge": "#000000"},
     "lines": [{"scene": "hook", "say": "이번 주 / 에이아이 / 탑 쓰리!", "show": "이번 주 / *AI* / *TOP3!*",
                "gap": 0.15, "sfx": {"TOP3!": "impact-bass-1"}}]}

맨 위의 caption  자막 글자 크기, 글자색, 강조색, 테두리색. 강조색은 배경에 없는 색으로 고른다
scene  장면 이름(영문). 같은 이름이 이어지면 한 장면이다
say    소리 나는 대로 쓴 한글. ' / ' 로 자막 묶음을 나눈다
show   화면에 보일 글. say 와 묶음 수가 같아야 한다. *별표* 사이의 어절은 강조색. 없으면 say 를 그대로 쓴다
caption  false 면 그 줄의 자막을 화면에 띄우지 않는다. 제목을 크게 띄워 놓고 그대로 읽는 줄에 쓴다
gap    다음 문장까지의 틈(초). 기본 0.15
sfx    {자막 묶음: 효과음}. 그 묶음을 말하는 순간에 울린다
       whoosh whoosh-short pop click click-soft typing key-press impact-bass-1 impact-bass-2 sparkle ping chime notification error
file   직접 녹음했거나 다른 서비스에서 만든 음성을 쓸 때 그 파일
music  깔아 둘 음악 파일(선택). 말보다 10dB 낮춰 깔고 끝에서 줄인다

다시 돌리면 고친 문장만 새로 읽는다. 쓰는 파일
    assets/voice.wav, timeline.json, compositions/captions.html   통째로 다시 쓴다
    index.html, compositions/<장면>.html                          없으면 만들고, 있으면 「시간표」 표시 사이만 다시 쓴다

장면 코드에서는 초를 적지 않고 cue("TOP3!") 처럼 자막 글로 시각을 부른다. lines[1] 은 그 장면의 두 번째 문장이 시작하는 시각, end 는 장면 길이.
"""
import argparse
import difflib
import hashlib
import json
import math
import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

import numpy as np
import soundfile as sf

TTS = "mlx-community/Qwen3-TTS-12Hz-1.7B-CustomVoice-8bit"
STT = "mlx-community/whisper-large-v3-turbo"
RATE = 24000
PACE = 7.4        # 초당 음절. 분석한 영상의 실측값
FASTEST = 1.5     # 당기는 한도. 받아쓰기 일치율은 1.6배까지 그대로였다
PAUSE = 0.14      # 문장 안의 쉼은 이 길이까지 줄인다
MATCH = 0.75      # 받아쓴 글과 대본이 이만큼 같지 않으면 다시 만든다
LINGER = 0.6      # 마지막 말 뒤에 소리가 이만큼 남으면 「음…」 같은 것이 덧붙었다. 멀쩡한 음성 21개는 0.42초까지였다
CAPTION = {"size": 92, "ink": "#ffffff", "accent": "#ffd029", "edge": "#000000"}
TAIL = 0.6        # 마지막 말이 끝난 뒤 남기는 시간

DIGITS = "영일이삼사오육칠팔구"
LETTERS = dict(zip("ABCDEFGHIJKLMNOPQRSTUVWXYZ", (
    "에이 비 씨 디 이 에프 지 에이치 아이 제이 케이 엘 엠 엔 오 피 큐 알 에스 티 유 브이 더블유 엑스 와이 지").split()))


def read_number(text):
    number, out = int(text), ""
    if number == 0:
        return DIGITS[0]
    for unit, name in ((10**8, "억"), (10**4, "만"), (1, "")):
        part, number = divmod(number, unit)
        if not part:
            continue
        chunk = ""
        for size, label in ((1000, "천"), (100, "백"), (10, "십"), (1, "")):
            digit, part = divmod(part, size)
            if digit:
                chunk += ("" if digit == 1 and label else DIGITS[digit]) + label
        out += ("" if chunk == "일" and name == "만" else chunk) + name
    return out


def sound(text):
    """견주기 위해 숫자와 대문자 약어를 소리로 바꾸고 글자만 남긴다."""
    text = re.sub(r"\d[\d,]*", lambda m: read_number(m[0].replace(",", "")), text)
    text = re.sub(r"[A-Z]{2,}", lambda m: "".join(LETTERS[c] for c in m[0]), text)
    return "".join(c for c in text.lower() if c.isalnum())


def split(text):
    return [part.strip() for part in text.split(" / ") if part.strip()]


def squeeze(audio):
    """앞뒤 무음을 자르고 문장 안의 긴 쉼을 줄인다."""
    hop = RATE // 100
    frames = len(audio) // hop
    level = np.sqrt((audio[: frames * hop].reshape(frames, hop) ** 2).mean(1) + 1e-12)
    loud = level > max(level.max() * 0.02, 1e-4)
    if not loud.any():
        sys.exit("소리가 없는 음성이 나왔다")
    first, last = np.flatnonzero(loud)[[0, -1]]
    first, last = max(first - 2, 0), min(last + 4, frames)
    keep, quiet = [], 0
    for index in range(first, last):
        quiet = 0 if loud[index] else quiet + 1
        if quiet <= PAUSE * 100:
            keep.append(audio[index * hop : (index + 1) * hop])
    return np.concatenate(keep)


def faster(audio, factor):
    if factor <= 1.01:
        return audio
    with tempfile.TemporaryDirectory() as tmp:
        source, target = Path(tmp) / "a.wav", Path(tmp) / "b.wav"
        sf.write(source, audio, RATE)
        subprocess.run(["ffmpeg", "-v", "error", "-y", "-i", source, "-af", f"atempo={factor:.4f}", "-ar", str(RATE), target], check=True)
        return sf.read(target, dtype="float32")[0]


def load(path):
    with tempfile.TemporaryDirectory() as tmp:
        target = Path(tmp) / "a.wav"
        subprocess.run(["ffmpeg", "-v", "error", "-y", "-i", path, "-ac", "1", "-ar", str(RATE), target], check=True)
        return sf.read(target, dtype="float32")[0]


def heard(audio):
    """받아쓴 글자, 글자마다의 시각, 마지막 말이 끝난 시각."""
    import mlx_whisper

    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp) / "a.wav"
        sf.write(path, audio, RATE)
        result = mlx_whisper.transcribe(str(path), path_or_hf_repo=STT, language="ko", word_timestamps=True,
                                        condition_on_previous_text=False)
    chars, times, last = "", [], 0.0
    for segment in result["segments"]:
        for word in segment.get("words", []):
            text = sound(word["word"])
            for index in range(len(text)):
                times.append(word["start"] + (word["end"] - word["start"]) * index / len(text))
            chars += text
            last = word["end"]
    return chars, times, last


def starts(parts, chars, times, length):
    """자막 묶음마다 말이 시작되는 시각. 대본의 글자를 받아쓴 글자에 맞춰 찾는다."""
    script = "".join(sound(part) for part in parts)
    matcher = difflib.SequenceMatcher(None, script, chars, autojunk=False)
    known = {0: 0.0, len(script): length}
    for block in matcher.get_matching_blocks():
        for offset in range(block.size):
            known.setdefault(block.a + offset, min(times[block.b + offset], length))
    spots = sorted(known)
    values = np.maximum.accumulate([known[spot] for spot in spots])
    out, position = [], 0
    for part in parts:
        out.append(float(np.interp(position, spots, values)))
        position += len(sound(part))
    return out, matcher.ratio()


def listen(line, audio):
    """받아써서 대본과 견준다. 음성, 글자, 시각, 일치율, 끝에 덧붙은 소리가 있는지."""
    parts, length = split(line["say"]), len(audio) / RATE
    chars, times, last = heard(audio)
    script = "".join(sound(part) for part in parts)
    blocks = [b for b in difflib.SequenceMatcher(None, script, chars, autojunk=False).get_matching_blocks() if b.size]
    said_all = bool(blocks) and blocks[-1].a + blocks[-1].size == len(script)
    added = length - last > LINGER or (said_all and blocks[-1].b + blocks[-1].size < len(chars))
    return audio, chars, times, starts(parts, chars, times, length)[1], added


CUES = ("/* 시간표: voice.py 가 다시 쓴다 */", "/* 시간표 끝 */")
CLIPS = ("<!-- 시간표: voice.py 가 다시 쓴다 -->", "<!-- 시간표 끝 -->")

FONTS = """@font-face { font-family: "Pretendard"; font-weight: 900; src: url("assets/fonts/Pretendard-Black.woff2") format("woff2"); }
    @font-face { font-family: "Pretendard"; font-weight: 700; src: url("assets/fonts/Pretendard-Bold.woff2") format("woff2"); }"""

SCENE = """<template>
  <style>
    __FONTS__
    #root { position: absolute; inset: 0; font-family: "Pretendard"; word-break: keep-all; }
  </style>
  <div id="root" data-composition-id="__NAME__" data-width="1080" data-height="1920">
  </div>
  <script>
    __CUES__
    const tl = gsap.timeline({ paused: true });
    window.__timelines["__NAME__"] = tl;
  </script>
</template>
"""

INDEX = """<!doctype html>
<html lang="ko">
  <head>
    <meta charset="UTF-8" />
    <meta name="viewport" content="width=1080, height=1920" />
    <script src="https://cdn.jsdelivr.net/npm/gsap@3.15.0/dist/gsap.min.js"></script>
    <style>
    __FONTS__
      * { margin: 0; padding: 0; box-sizing: border-box; }
      html, body { width: 1080px; height: 1920px; overflow: hidden; }
      #root { position: relative; width: 1080px; height: 1920px; font-family: "Pretendard"; word-break: keep-all; }
      #ground { position: absolute; inset: 0; }
    </style>
  </head>
  <body>
    <div id="root" data-composition-id="main" data-start="0" data-duration="0" data-width="1080" data-height="1920">
      <div id="ground"></div>
      __CLIPS__
    </div>
    <script>
      __CUES__
      const tl = gsap.timeline({ paused: true });
      window.__timelines["main"] = tl;
    </script>
  </body>
</html>
"""

CAPTIONS = """<template>
  <style>
    @font-face { font-family: "Caption"; font-weight: 900; src: url("assets/fonts/Pretendard-Black.woff2") format("woff2"); }
    #root { position: absolute; inset: 0; }
    /* 글자가 튀어 커져도 y 1248 을 안 넘는 자리. 그 아래는 TikTok, Reels, Shorts 의 버튼과 설명이 덮는다 */
    .cap { position: absolute; left: 90px; width: 900px; bottom: 692px; text-align: center; white-space: nowrap;
           font: 900 __SIZE__px/1.2 "Caption"; letter-spacing: -0.01em; color: __INK__; }
    /* 글자 테두리. Chrome 의 -webkit-text-stroke 는 모서리가 각져서 그림자를 둘러 찍는다 */
    .cap span { display: inline-block; text-shadow: __RING__; }
    .cap .hot { color: __ACCENT__; }
  </style>
  <div id="root" data-composition-id="captions" data-width="1080" data-height="1920">
__GROUPS__
  </div>
  <script>
    const tl = gsap.timeline({ paused: true });
    const groups = __DATA__;
    for (const [id, start, words] of groups) {
      const box = document.getElementById(id);
      const wide = Math.max(...[...box.children].map((c) => c.offsetLeft + c.offsetWidth)) - box.firstElementChild.offsetLeft;
      if (wide > 800) box.style.fontSize = (__SIZE__ * 800) / wide + "px";
      words.forEach((at, i) => {
        tl.fromTo(box.children[i], { opacity: 0, scale: 0.82 }, { opacity: 1, scale: 1, duration: 0.1, ease: "back.out(2)" }, at);
      });
    }
    window.__timelines["captions"] = tl;
  </script>
</template>
"""


def captions(timeline, size, ink, accent, edge):
    html, data = [], []
    for number, group in enumerate(g for g in timeline["captions"] if not g.get("hidden")):
        name = f"cap-{number}"
        words = []
        hot = False
        for word in group["show"].split():
            clean = word.replace("*", "").replace("&", "&amp;").replace("<", "&lt;")
            words.append(f'<span{" class=hot" if hot or "*" in word else ""}>{clean}</span>')
            hot ^= word.count("*") % 2 == 1
        length = group["end"] - group["start"]
        spoken = [len(sound(w)) for w in group["show"].replace("*", "").split()]
        at, passed = [], 0
        for count in spoken:
            at.append(round(group["start"] + length * 0.8 * passed / max(sum(spoken), 1), 3))
            passed += count
        html.append(f'    <div id="{name}" class="cap clip" data-start="{group["start"]}" data-duration="{round(length, 3)}" '
                    f'data-track-index="1">{" ".join(words)}</div>')
        data.append([name, group["start"], at])
    page = CAPTIONS
    ring = ", ".join(f"{13 * math.cos(math.tau * i / 32):.1f}px {13 * math.sin(math.tau * i / 32):.1f}px 0 {edge}" for i in range(32))
    for key, value in {"RING": ring, "SIZE": size, "INK": ink, "ACCENT": accent,
                       "GROUPS": "\n".join(html), "DATA": json.dumps(data)}.items():
        page = page.replace(f"__{key}__", str(value))
    return page


def between(text, marks, inside):
    """두 표시 사이를 갈아 끼운다."""
    first, last = marks
    if first not in text or last not in text:
        return None
    head, rest = text.split(first, 1)
    return head + first + "\n" + inside + "\n" + last + rest.split(last, 1)[1]


def cue_code(captions, lines, start, end):
    cues = {}
    for group in captions:
        cues.setdefault(group["show"].replace("*", ""), round(group["start"] - start, 3))
    return (f"const cues = {json.dumps(cues, ensure_ascii=False)}, lines = {json.dumps([round(l['start'] - start, 3) for l in lines])}, "
            f"end = {round(end - start, 3)};\n"
            'const cue = (text) => { if (!(text in cues)) throw new Error("자막에 없는 글: " + text); return cues[text]; };')


def seconds(path):
    return float(subprocess.run(["ffprobe", "-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0", path],
                                capture_output=True, text=True, check=True).stdout)


def effect(name, out):
    """HyperFrames 에 든 무료 효과음을 받아 둔다."""
    target = out / f"assets/sfx/{name}.mp3"
    if not target.exists():
        target.parent.mkdir(parents=True, exist_ok=True)
        said = subprocess.run(["npx", "-y", "hyperframes", "media-use", "resolve", "--type", "sfx", "--intent", name, "--local-only",
                               "--project", "."], cwd=out, capture_output=True, text=True, env={**os.environ, "HYPERFRAMES_NO_TELEMETRY": "1"})
        found = re.search(r"→ (\S+\.\w+)", said.stdout)
        if not found:
            sys.exit(f"효과음을 찾지 못했다: {name}\n{(said.stdout + said.stderr)[-300:]}")
        shutil.copy(out / found[1], target)
    return target


def wire(out, timeline, sounds, music):
    """소리에서 나온 시각을 장면 파일과 index.html 에 건다."""
    clips, stubs = [], []
    for scene in timeline["scenes"]:
        name, start, end = scene["scene"], scene["start"], scene["end"]
        inside = lambda items: [i for i in items if start - 0.001 <= i["start"] < end - 0.001]
        code = cue_code(inside(timeline["captions"]), inside(timeline["lines"]), start, end)
        path = out / f"compositions/{name}.html"
        if not path.exists():
            path.write_text(SCENE.replace("__FONTS__", FONTS).replace("__NAME__", name).replace("__CUES__", "\n".join(CUES)), encoding="utf-8")
            stubs.append(str(path))
        page = between(path.read_text(encoding="utf-8"), CUES, code)
        if page is None:
            sys.exit(f"{path} 의 <script> 에 이 두 줄이 있어야 시각을 건다\n  {CUES[0]}\n  {CUES[1]}")
        path.write_text(page, encoding="utf-8")
        clips.append(f'<div id="{name}" data-composition-id="{name}" data-composition-src="compositions/{name}.html" data-start="{start}" '
                     f'data-duration="{round(end - start, 3)}" data-track-index="1" data-track-kind="graphics" data-width="1080" data-height="1920"></div>')
    total = timeline["duration"]
    clips.append(f'<div id="captions" data-composition-id="captions" data-composition-src="compositions/captions.html" data-start="0" '
                 f'data-duration="{total}" data-track-index="5" data-track-kind="captions" data-width="1080" data-height="1920"></div>')
    clips.append(f'<audio id="voice" src="assets/voice.wav" data-start="0" data-duration="{total}" data-track-index="10" data-volume="1"></audio>')
    if music:
        subprocess.run(["ffmpeg", "-v", "error", "-y", "-stream_loop", "-1", "-i", music, "-t", str(total), "-af",
                        f"loudnorm=I=-25:TP=-3:LRA=7,afade=t=out:st={max(total - 1.2, 0)}:d=1.2", "-ar", "48000", out / "assets/music.wav"], check=True)
        clips.append(f'<audio id="music" src="assets/music.wav" data-start="0" data-duration="{total}" data-track-index="11" data-volume="1"></audio>')
    for number, (at, name) in enumerate(sounds):
        length = min(seconds(effect(name, out)), total - at)
        clips.append(f'<audio id="sfx-{number}" src="assets/sfx/{name}.mp3" data-start="{at}" data-duration="{round(length, 3)}" '
                     f'data-track-index="{12 + number % 4}" data-volume="0.4"></audio>')
    index = out / "index.html"
    page = index.read_text(encoding="utf-8") if index.exists() else ""
    if CLIPS[0] not in page:
        page = INDEX.replace("__FONTS__", FONTS).replace("__CLIPS__", "\n".join(CLIPS)).replace("__CUES__", "\n".join(CUES))
        stubs.append(str(index))
    page = between(page, CLIPS, "\n".join(clips))
    page = between(page, CUES, cue_code(timeline["captions"], timeline["lines"], 0, total)) or page
    page = re.sub(r'(data-composition-id="main"[^>]*?data-duration=")[^"]*', rf"\g<1>{total}", page)
    index.write_text(page, encoding="utf-8")
    return stubs


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("script", type=Path)
    parser.add_argument("--out", type=Path, default=Path("."), help="HyperFrames 프로젝트 폴더")
    parser.add_argument("--pace", type=float, default=PACE, help=f"맞출 말 속도, 초당 음절 (기본 {PACE})")
    args = parser.parse_args()

    script = json.loads(args.script.read_text(encoding="utf-8"))
    speaker, instruct = script.get("speaker", "sohee"), script.get("instruct", "밝고 자신 있게, 또박또박 말한다")
    for number, line in enumerate(script["lines"], 1):
        say, show = split(line["say"]), split(line.get("show", line["say"]))
        if len(say) != len(show):
            sys.exit(f"{number}번째 줄: say 는 {len(say)}묶음, show 는 {len(show)}묶음이다\n  {line['say']}\n  {line['show']}")
        if re.search(r"[0-9A-Za-z]", line["say"]) and "file" not in line:
            sys.exit(f"{number}번째 줄: say 의 숫자와 영문을 소리 나는 한글로 바꾼다\n  {line['say']}")
        for text in line.get("sfx", {}):
            if text not in [part.replace("*", "") for part in show]:
                sys.exit(f"{number}번째 줄: sfx 의 「{text}」 가 show 에 없다\n  {line.get('show', line['say'])}")

    cache = args.out / "assets/voice"
    cache.mkdir(parents=True, exist_ok=True)
    (args.out / "compositions").mkdir(exist_ok=True)
    model, takes = None, []
    for number, line in enumerate(script["lines"], 1):
        parts = split(line["say"])
        if "file" in line:
            audio = squeeze(load(args.script.parent / line["file"]))
            takes.append((line, *listen(line, audio)))
            continue
        text = " ".join(parts)
        key = hashlib.sha1(f"{TTS}|{speaker}|{instruct}|{text}".encode()).hexdigest()[:8]
        path = cache / f"{number:02d}-{key}.wav"
        same = sorted(cache.glob(f"*-{key}.wav"))
        best = None
        if same:
            best = listen(line, sf.read(same[0], dtype="float32")[0])
            if same[0] != path:
                same[0].rename(path)
        if best is None or best[4]:
            if model is None:
                from mlx_audio.tts.utils import load_model
                model = load_model(TTS)
            for _ in range(3):
                pieces = list(model.generate(text=text, voice=speaker, lang_code="korean", instruct=instruct))
                take = listen(line, squeeze(np.concatenate([np.array(piece.audio) for piece in pieces]).astype("float32")))
                if best is None or (not take[4], take[3]) > (not best[4], best[3]):
                    best = take
                if take[3] >= MATCH and not take[4]:
                    break
            sf.write(path, best[0], RATE)
        for old in cache.glob(f"{number:02d}-*.wav"):
            if old != path:
                old.unlink()
        takes.append((line, *best))

    syllables = sum(len(sound(" ".join(split(line["say"])))) for line, *_ in takes)
    raw = syllables / sum(len(audio) / RATE for _, audio, *_ in takes)
    clock, mix, timeline = 0.0, [], {"scenes": [], "lines": [], "captions": []}
    doubts, sounds = [], []
    for number, (line, audio, chars, times, ratio, added) in enumerate(takes, 1):
        own = len(sound(" ".join(split(line["say"])))) / (len(audio) / RATE)
        factor = float(np.clip(args.pace / own, 1.0, FASTEST))
        audio = faster(audio, factor)
        length = len(audio) / RATE
        begins, _ = starts(split(line["say"]), chars, [t / factor for t in times], length)
        gap = float(line.get("gap", 0.15))
        start, end = clock, clock + length
        shows = split(line.get("show", line["say"]))
        for index, show in enumerate(shows):
            stop = begins[index + 1] if index + 1 < len(begins) else length + gap
            timeline["captions"].append({"start": round(start + begins[index], 3), "end": round(start + stop, 3), "show": show,
                                         **({"hidden": True} if line.get("caption") is False else {})})
            if show.replace("*", "") in line.get("sfx", {}):
                sounds.append((round(start + begins[index], 3), line["sfx"][show.replace("*", "")]))
        timeline["lines"].append({"scene": line["scene"], "start": round(start, 3), "end": round(end, 3), "say": line["say"], "match": round(ratio, 2)})
        if timeline["scenes"] and timeline["scenes"][-1]["scene"] == line["scene"]:
            timeline["scenes"][-1]["end"] = round(end + gap, 3)
        else:
            timeline["scenes"].append({"scene": line["scene"], "start": round(start, 3), "end": round(end + gap, 3)})
        if added:
            doubts.append(f"  {number}번째 줄 끝에 대본에 없는 소리가 붙은 것 같다: 들림 「{chars}」")
        if ratio < MATCH:
            doubts.append(f"  {number}번째 줄 일치 {ratio:.0%}: 대본 「{sound(line['say'])}」 들림 「{chars}」")
        mix += [audio, np.zeros(int(gap * RATE), "float32")]
        clock = end + gap
    mix.append(np.zeros(int(TAIL * RATE), "float32"))
    timeline["duration"] = round(clock + TAIL, 3)
    timeline["scenes"][-1]["end"] = timeline["duration"]
    timeline["captions"][-1]["end"] = timeline["duration"]

    raw_voice = args.out / "assets/voice/mix.wav"
    sf.write(raw_voice, np.concatenate(mix), RATE)
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-i", raw_voice, "-af", "loudnorm=I=-15:TP=-1.5:LRA=7", "-ar", "48000",
                    args.out / "assets/voice.wav"], check=True)
    raw_voice.unlink()
    (args.out / "timeline.json").write_text(json.dumps(timeline, ensure_ascii=False, indent=1), encoding="utf-8")
    (args.out / "compositions/captions.html").write_text(
        captions(timeline, **{**CAPTION, **script.get("caption", {})}), encoding="utf-8")
    music = args.script.parent / script["music"] if script.get("music") else None
    stubs = wire(args.out, timeline, sounds, music)

    print(f"길이 {timeline['duration']:.1f}초, {len(takes)}문장, 말 속도 초당 {syllables / (clock - 0.15 * len(takes)):.1f}음절 (원음 {raw:.1f})")
    for scene in timeline["scenes"]:
        print(f"  {scene['start']:6.2f} - {scene['end']:6.2f}  {scene['scene']}")
    if stubs:
        print("새로 만든 빈 파일. 여기에 화면을 그린다:\n  " + "\n  ".join(stubs))
    if doubts:
        print("대본대로 읽지 않은 것 같은 줄. say 를 고쳐 다시 돌리거나 직접 들어 본다:")
        print("\n".join(doubts))
    if not (args.out / "assets/fonts/Pretendard-Black.woff2").exists():
        print("자막 글꼴이 없다: assets/fonts/Pretendard-Black.woff2")


if __name__ == "__main__":
    main()
