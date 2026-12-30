---
name: talking-head-edit
description: Edits a recording of a person speaking to the camera step by step: finds slips and repeated takes, lists them, cuts only what the user approved, shortens the pauses, and finishes it as a vertical short or a long explainer. Use it to edit a talking video, take out bad takes, or turn a recording into a Reel or a YouTube video. Not when the times to cut are already set or only captions, ratio or size change (clip-edit), or for a new video without a recording (html-video).
---

# 말하는 녹화본 편집

무엇을 자를지는 사람이 정한다. 스크립트는 후보를 찾고, 승인받은 구간을 자르고, 말의 시각을 다시 계산한다. 원본 녹화 파일은 고치지 않는다.

```bash
S="<이 스킬 폴더>/scripts"
```

## 1. 받아쓰기

단어마다 시작과 끝 시각이 있는 JSON 이 필요하다: `{ "words": [{ "text", "start", "end" }] }`.

- 이 컴퓨터에서: `html-video` 스킬의 실행기로 `hf transcribe raw.mp4 --model small --language ko`. 녹음이 밖으로 나가지 않는다. 결과가 단어 배열뿐이면 `{"words": [...]}` 로 감싼다.
- ElevenLabs: `node "$S/transcribe-elevenlabs.mjs" raw.mp4 --language ko`. 소리를 ElevenLabs 서버로 올리고 돈이 든다. 두 가지를 알리고 승인받은 뒤에 쓴다. 키는 환경 변수 `ELEVENLABS_API_KEY` 로만 받는다.

## 2. 말실수를 먼저, 쉬는 구간은 나중에

이 순서를 지킨다. 쉬는 구간을 먼저 줄이면 문장 사이의 틈이 없어져, 같은 문장을 다시 말한 곳을 찾지 못한다.

```bash
node "$S/find-cut-candidates.mjs" raw.json --out-dir work          # 후보: work/raw.cut-candidates.md
node "$S/apply-cuts.mjs" raw.json --cuts work/approved.json --video raw.mp4 --out-dir work --output work/clean.mp4 --apply
node "$S/cut-silences.mjs" work/raw.mistakes-transcript.json --video work/clean.mp4 --out-dir work --output work/tight.mp4 --apply
```

1. 후보를 앞뒤 문장과 함께 읽는다. "절대, 절대" 처럼 일부러 되풀이한 말도 후보로 나온다. 스크립트는 글자가 비슷한 것만 찾으므로, 받아쓴 글 전체도 읽어 말이 꼬인 곳을 더 찾는다.
2. 자를 것마다 시각, 없어지는 말, 남는 말, 추천을 표로 보여 주고 승인을 받는다.
3. 승인받은 것만 `work/approved.json` 에 `{"cuts": [{"start": 7.46, "end": 10.66, "reason": "다시 말함"}]}` 로 적는다.
4. `--apply` 를 빼면 영상은 만들지 않고 계산만 한다. 먼저 그렇게 불러 줄어드는 길이를 본다.

잘린 자리를 원본과 나란히 보는 페이지는 `build-edl-review.mjs` 로 만든다. 자세한 옵션은 `references/cut-mistakes.md`, `references/cut-silences.md` 에 있다. `--apply` 는 `ffmpeg` 7 이상이 필요하다.

## 3. 꾸미기

컷 편집만 시켰으면 여기서 끝낸다.

| 만들 것 | 읽을 것 |
|---|---|
| 세로 쇼츠 · 릴스 | `references/short-form.md`, 수치는 `references/playbook.md` |
| 몇 분짜리 설명 영상의 화면 | `references/storytelling.md` |

그래픽과 자막은 `html-video` 스킬로 만들어 얹는다. 말의 시각은 `work/` 의 마지막 `*-transcript.json` 을 쓴다. 자막 글꼴로 적힌 Montserrat 는 한글이 없으니 Pretendard 같은 굵은 한글 글꼴로 바꾼다. 화면 계획을 `assets/plan.json` 으로 적었으면 `validate-plan.mjs`, `validate-footage.mjs`, `validate-beat-sync.mjs` 로 시각이 맞는지 확인한다.

## 넘기기 전

- 잘린 자리마다 앞뒤 1초를 확인해 단어 끝이 잘리지 않았는지 본다. 받아쓰기는 잘린 단어도 맞게 적으므로 글만으로는 알 수 없다. 소리를 직접 듣지 못했으면 그렇게 말한다.
- 얼굴 위, 특히 입과 턱에 자막이 올라가지 않았는지 프레임으로 본다.
- 원본 길이, 결과 길이, 자른 곳의 수, 사용자가 다시 봐야 할 곳을 함께 알린다.
- 하지 않은 말을 만들어 넣지 않는다. 문장 순서를 바꾸거나 뜻이 달라지는 자리를 자를 때는 먼저 묻는다.
