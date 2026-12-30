#!/usr/bin/env python3
# /// script
# requires-python = ">=3.11"
# dependencies = ["numpy", "pillow", "yt-dlp"]
# ///
"""영상 하나를 AI 가 볼 수 있는 그림과 숫자로 바꾼다.

  uv run watch.py <주소나 파일> --out <폴더>                 처음부터 끝까지
  uv run watch.py <주소나 파일> --out <폴더> --from 2.1 --to 2.9   그 구간을 프레임마다
      … --crop 340,1660,1040,200                            그 자리(원본 픽셀 x,y,너비,높이)만 크게
  uv run watch.py <주소나 파일> --out <폴더> --words ko       말을 받아써 말 속도까지

릴스 · 쇼츠 · 유튜브 주소, 영상이 든 웹 페이지 주소, 영상 파일을 받는다. ffmpeg 가 있어야 한다.
"""
import argparse, json, re, subprocess, sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont

CUT = 0.03        # 한 프레임에 이만큼 넘게 바뀌고
CUT_JUMP = 4      # 앞뒤 0.3초의 보통 움직임보다 이 배수를 넘으면 장면이 바뀐 것으로 본다
SWAP = 0.4        # 앞뒤 0.2초의 색 분포가 이만큼 다르면 흐려지거나 쓸리며 넘어간 것으로 본다
CUT_GAP = 0.5     # 이보다 가까운 것은 하나로 친다
HELD = 0.001      # 바뀐 점이 화면의 0.1%도 안 되면 멈춰 있는 프레임으로 본다
SMALL = 128


def run(*cmd, **kw):
    return subprocess.run([str(c) for c in cmd], capture_output=True, check=True, **kw)


def fetch(source, out):
    if Path(source).is_file():
        return Path(source)
    file = out / "video.mp4"
    kept = out / "source.txt"
    if not (file.exists() and kept.exists() and kept.read_text() == source):
        file.unlink(missing_ok=True)
        done = subprocess.run([sys.executable, "-m", "yt_dlp", "-q", "--no-warnings", "--playlist-items", "1",
                               "-f", "bv*[height<=1920]+ba/b", "--merge-output-format", "mp4",
                               "--write-info-json", "-o", str(out / "video.%(ext)s"), source],
                              capture_output=True, text=True)
        if done.returncode or not file.exists():
            sys.exit(f"영상을 받지 못했다. 로그인이 필요한 글이거나 영상이 없는 페이지다.\n{done.stderr.strip()[-400:]}")
        kept.write_text(source)
    return file


def probe(file):
    d = json.loads(run("ffprobe", "-v", "error", "-show_streams", "-show_format", "-of", "json", file).stdout)
    v = next(s for s in d["streams"] if s["codec_type"] == "video")
    a, b = map(int, v["avg_frame_rate"].split("/"))
    w, h = v["width"], v["height"]
    if any(abs(int(s.get("rotation", 0))) == 90 for s in v.get("side_data_list", [])):
        w, h = h, w
    return dict(duration=round(float(d["format"]["duration"]), 2), width=w, height=h, fps=round(a / max(b, 1), 2),
                sound=any(s["codec_type"] == "audio" for s in d["streams"]))


def frames(file, fps, width, height, start=0.0, length=None, only=None, crop=None):
    cut = ["-ss", start] + (["-t", length] if length else [])
    end = ["-frames:v", only] if only else []
    part = "crop={2}:{3}:{0}:{1},".format(*crop) if crop else ""
    p = subprocess.Popen([str(c) for c in ["ffmpeg", "-v", "error", *cut, "-i", file, "-vf",
                          f"{part}fps={fps},scale={width}:{height}", *end, "-f", "rawvideo", "-pix_fmt", "rgb24", "-"]],
                         stdout=subprocess.PIPE)
    size = width * height * 3
    while len(b := p.stdout.read(size)) == size:
        yield np.frombuffer(b, np.uint8).reshape(height, width, 3)
    p.wait()


def colors(frame):
    """네 구역마다 색이 어떻게 나뉘는지. 카메라가 움직여도 잘 안 바뀌고 장면이 바뀌면 크게 바뀐다."""
    k = (frame // 43).astype(int) @ (36, 6, 1)
    half = SMALL // 2
    return np.stack([np.bincount(k[y:y + half, x:x + half].ravel(), minlength=216) / half ** 2
                     for y in (0, half) for x in (0, half)])


def change(file, fps, **kw):
    """프레임마다 앞 프레임에서 움직인 양(0~1), 색 분포, 멈춰 있는지."""
    before, moved, palette, held = None, [], [], []
    for f in frames(file, fps, SMALL, SMALL, **kw):
        now = f.astype(np.int16)
        gap = np.abs(now - before) if before is not None else np.zeros_like(now)
        moved.append(float(gap.mean() / 255))
        held.append(before is not None and float((gap.max(2) > 6).mean()) < HELD)
        palette.append(colors(f))
        before = now
    return np.array(moved), np.array(palette), np.array(held)


def cuts(moved, palette, fps):
    """한 프레임에 바뀐 곳(컷)과 흐려지거나 쓸리며 넘어간 곳을 같이 찾는다."""
    near, side = round(fps * 0.3), round(fps * 0.2)
    marks = []
    for i in range(1, len(moved)):
        usual = np.median(np.delete(moved[max(1, i - near):i + near + 1], min(i - 1, near)))
        if moved[i] > CUT and moved[i] > usual * CUT_JUMP:
            marks.append((2 + moved[i], i))
        elif side <= i < len(moved) - side:
            swap = np.abs(palette[i + side] - palette[i - side]).sum(1).mean() / 2
            if swap > SWAP:
                marks.append((swap, i))
    found = []
    for _, i in sorted(marks, reverse=True):
        if all(abs(i - j) / fps > CUT_GAP for j in found):
            found.append(i)
    return [round(i / fps, 2) for i in sorted(found)]


def longest(held):
    """멈춰 있는 프레임이 가장 길게 이어진 곳의 시작과 길이(프레임)."""
    best, start = (0, 0), None
    for i, still in enumerate([*held, False]):
        if still and start is None:
            start = i
        elif not still and start is not None:
            best, start = max(best, (start, i - start), key=lambda b: b[1]), None
    return best


def spread(file, fps, area, **kw):
    """첫 프레임과 달라진 곳을 감싸는 상자(원본 픽셀 x1,y1,x2,y2). 채워지는 끝, 커지는 지름을 이것으로 잰다."""
    x, y, w, h = area
    shrink = max(1, round(max(w, h) / 720))
    first, out = None, []
    for f in frames(file, fps, w // shrink, h // shrink, crop=area, **kw):
        f = f.astype(np.int16)
        first = f if first is None else first
        mark = np.abs(f - first).max(2) > 24
        rows, cols = np.flatnonzero(mark.sum(1) > 1), np.flatnonzero(mark.sum(0) > 1)
        out.append(None if not len(rows) or not len(cols) else
                   (x + cols[0] * shrink, y + rows[0] * shrink, x + (cols[-1] + 1) * shrink, y + (rows[-1] + 1) * shrink))
    return out


def sheet(file, info, times, path, crop=None):
    tall = crop[3] / crop[2] if crop else info["height"] / info["width"]
    columns, width = (7, 270) if tall > 1.2 else (3, 640) if tall < 0.4 else (4, 480) if tall < 0.8 else (5, 380)
    height = round(width * tall / 2) * 2
    font = ImageFont.load_default(size=22)
    page, pages = columns * max(1, 1900 // (height + 6)), []
    for n in range(0, len(times), page):
        part = times[n:n + page]
        rows = -(-len(part) // columns)
        board = Image.new("RGB", (columns * (width + 6), rows * (height + 6)), "#111")
        draw = ImageDraw.Draw(board)
        for i, t in enumerate(part):
            got = next(frames(file, info["fps"], width, height, start=max(0, t), only=1, crop=crop), None)
            if got is None:
                continue
            x, y = i % columns * (width + 6), i // columns * (height + 6)
            board.paste(Image.fromarray(got), (x, y))
            draw.rectangle((x, y, x + 82, y + 28), fill="#000")
            draw.text((x + 6, y + 2), f"{t:.2f}", font=font, fill="#ffe14d")
        name = path.with_name(f"{path.stem}{f'-{n // page + 1}' if len(times) > page else ''}.png")
        board.save(name)
        pages.append(name)
    return pages


def loudness(file):
    text = run("ffmpeg", "-hide_banner", "-i", file, "-af", "ebur128=peak=true", "-f", "null", "-").stderr.decode()
    tail = text[text.rfind("Summary:"):]
    pick = lambda k: float(m.group(1)) if (m := re.search(k + r":\s+(-?[\d.]+)", tail)) else None
    return dict(lufs=pick("I"), peak=pick("Peak"))


def spoken(file, language, out):
    run("ffmpeg", "-y", "-v", "error", "-i", file, "-ac", "1", "-ar", "16000", out / "words.wav")
    run("uvx", "--python", "3.12", "--with", "numba>=0.61", "--from", "mlx-whisper", "mlx_whisper", out / "words.wav",
        "--model", "mlx-community/whisper-large-v3-turbo", "--language", language, "--word-timestamps", "True",
        "--output-format", "json", "--output-dir", out)
    said = [w for s in json.loads((out / "words.json").read_text())["segments"] for w in s.get("words", [])]
    if not said:
        return None
    text = "".join(w["word"] for w in said).strip()
    sounds = len(re.findall(r"[가-힣]", text)) or len(text.split())
    gaps = [b["start"] - a["end"] for a, b in zip(said, said[1:])]
    talking = said[-1]["end"] - said[0]["start"]
    return dict(first=round(said[0]["start"], 2), per_second=round(sounds / max(talking, 0.1), 1),
                unit="음절" if re.search(r"[가-힣]", text) else "단어",
                pauses=[round(g, 2) for g in gaps if g > 0.5], text=text)


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("source"); p.add_argument("--out", required=True, type=Path)
    p.add_argument("--from", dest="start", type=float); p.add_argument("--to", type=float)
    p.add_argument("--crop", type=lambda v: tuple(int(n) for n in v.split(",")), help="x,y,너비,높이. 원본 픽셀")
    p.add_argument("--words", metavar="언어", help="말을 받아쓴다. ko, en 같은 언어 코드")
    a = p.parse_args()
    a.out.mkdir(parents=True, exist_ok=True)
    file = fetch(a.source, a.out)
    info = probe(file)
    print(f"{info['width']}×{info['height']} · {info['fps']}fps · {info['duration']}초 · {file}")

    if a.start is not None or a.to is not None or a.crop:
        start, to = a.start or 0.0, a.to or info["duration"]
        fps = info["fps"]
        moved, *_ = change(file, fps, start=start, length=to - start, crop=a.crop)
        step = max(1, round(len(moved) / 40))
        times = [round(start + i / fps, 3) for i in range(0, len(moved), step)]
        pages = sheet(file, info, times, a.out / f"part-{start:.2f}-{to:.2f}{'-crop' if a.crop else ''}.png", a.crop)
        top = moved.max() or 1
        print("프레임마다 움직인 양(가장 큰 것이 100):")
        print("  " + " ".join(f"{m / top * 100:.0f}" for m in moved))
        area = a.crop or (0, 0, info["width"], info["height"])
        print("첫 프레임과 달라진 곳의 상자(초: 왼쪽 위 → 오른쪽 아래, 너비×높이):")
        for i, box in enumerate(spread(file, fps, area, start=start, length=to - start)):
            if box and i % step == 0:
                print(f"  {start + i / fps:.3f}: {box[0]},{box[1]} → {box[2]},{box[3]}  {box[2] - box[0]}×{box[3] - box[1]}")
        print("그림:", *pages, sep="\n  ")
        return

    fps = min(info["fps"], 30)
    moved, palette, held = change(file, fps)
    found = cuts(moved, palette, fps)
    shots = np.diff([0, *found, info["duration"]])
    print(f"화면이 크게 바뀐 곳 {len(found)}번, 간격 가운데값 {np.median(shots):.2f}초 (가장 짧은 {shots.min():.2f} · 긴 {shots.max():.2f})")
    print("  시각(어림이니 그림과 같이 본다):", *found)
    still = float(held.mean())
    since, count = longest(held)
    print(f"멈춰 있는 프레임 {still * 100:.0f}%" + (f", 가장 길게 멈춘 곳은 {since / fps:.1f}초부터 {count / fps:.1f}초 동안" if count else ""))
    report = dict(info, source=a.source, cuts=found, still=round(still, 2), longest_still=round(count / fps, 2))
    if info["sound"]:
        report["loudness"] = loudness(file)
        quiet = (report["loudness"]["lufs"] or -70) < -60
        print("소리 없음(소리 줄은 있는데 비어 있다)" if quiet else
              f"소리 {report['loudness']['lufs']} LUFS, 최고 {report['loudness']['peak']} dBFS")
        if a.words and not quiet:
            report["speech"] = said = spoken(file, a.words, a.out)
            if said:
                print(f"말은 {said['first']}초에 시작, 1초에 {said['per_second']}{said['unit']}, 0.5초 넘는 쉼 {len(said['pauses'])}번")
                print("  받아쓴 말(고유명사는 틀리게 적힐 수 있다):", said["text"])
    else:
        print("소리 없음")

    step = max(0.2, info["duration"] / 60)
    pages = sheet(file, info, [round(t, 2) for t in np.arange(0, info["duration"], step)], a.out / "all.png")
    pages += sheet(file, info, [round(t, 2) for t in np.arange(0, min(3, info["duration"]), 0.2)], a.out / "opening.png")
    (a.out / "report.json").write_text(json.dumps(report, ensure_ascii=False, indent=1))
    print("그림(시간 순서, 왼쪽 위가 그 장면의 초):", *pages, sep="\n  ")


if __name__ == "__main__":
    main()
