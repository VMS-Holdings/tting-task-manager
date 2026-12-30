---
name: html-video
description: Writes a new video in HTML from text, a web address, data or a recording and renders it to MP4 with HyperFrames. Use it for explainers, launch and promo videos, videos of moving numbers and charts, map videos, music videos, moving type, and captions, title cards and lower thirds to put on a video. Not for a vertical video for Reels, Shorts or TikTok (short-form-video), cutting, joining or shrinking an existing video (clip-edit), cleaning up a recording of a person speaking (talking-head-edit), a cinematic promo made from captures of the real product (product-promo), a cartoon story (cartoon-short), or something that plays in the browser without an MP4 (web-motion).
---

# HTML 로 영상 만들기

HyperFrames 는 HTML 한 벌을 프레임마다 멈춰 찍어 MP4 로 만든다. 같은 파일이면 언제 뽑아도 같은 영상이 나온다. 원본 지침은 `kit/` 에 있고 영어다.

## 실행

모든 `npx hyperframes <명령>` 은 이 스킬 폴더의 `scripts/hf <명령>` 으로 바꿔, 영상 프로젝트 폴더에서 부른다. Node.js 22.19 이상과 FFmpeg 가 있어야 한다. 처음 부르면 npm 에서 HyperFrames 와 크롬을 내려받으므로 그 전에 알린다.

```bash
HF="<이 스킬 폴더>/scripts/hf"
"$HF" doctor --json                       # 빠진 것 확인
"$HF" init my-video --skip-skills         # 새 프로젝트
"$HF" check --json                        # 고칠 것
"$HF" snapshot --at 1,4,9                 # 프레임을 그림으로 보기
"$HF" preview --background                # 사용자에게 줄 미리 보기 주소
"$HF" render --quality looks -o out.mp4   # 초안은 draft, 최종은 delivery
```

## 읽을 것

`kit/hyperframes/guide.md` 를 먼저 읽는다. 지켜야 할 규칙 12개와 일하는 순서가 거기 있다. 나머지는 필요할 때 연다. 폴더가 없는 이름은 `kit/hyperframes/references/` 안의 파일이다.

| 하려는 일 | 파일 |
|---|---|
| 15초가 넘는 이야기 | `story.md`, `spec.md` |
| 영상 종류별 모양(출시, 설명, 음악, 숫자, 세로, 3D, 캐릭터) | `types/` 의 해당 파일 |
| 색과 글꼴 정하기 | `look.md` |
| 움직임, 자막, 소리 | `motion.md`, `captions.md`, `sound.md` |
| 명령의 옵션 | `kit/hyperframes-cli/guide.md` |
| 만들어진 전환 · 차트 · 자막 모양 찾아 넣기 | `kit/hyperframes-registry/guide.md` |
| 음악, 효과음, 목소리, 사진, 받아쓰기 | `kit/media-use/guide.md` |
| 넘기기 전 점검 | `review.md` |

## 한국어 영상

- 기본으로 든 글꼴에는 한글이 없다. Pretendard 나 Noto Sans KR 의 `.woff2` 를 `assets/fonts/` 에 두고 `@font-face` 로 건다. 빠뜨리면 이 컴퓨터에서는 멀쩡해 보여도 다른 곳에서 뽑을 때 글자가 바뀐다.
- 받아쓰기 기본 모델은 영어용이라 한국어 말을 영어로 **번역해** 버린다. `transcribe <파일> --model small --language ko` 로 부르고, 사람 이름과 제품 이름은 눈으로 고친다.
- 만들어진 전환이나 차트를 찾는 `catalog --query` 는 영어로 묻는다. 한국어로 물으면 아무것도 나오지 않는다.

## 돈과 전송

- `scripts/hf` 와 `kit/` 의 스크립트는 HyperFrames 의 사용 기록을 보내지 않는다. 원본의 `npx hyperframes` 를 바로 부르면 보낸다. 원본의 `feedback` 명령(평점과 문제 보고)은 사용자가 보내라고 할 때만 쓴다.
- 무료이고 이 컴퓨터에서 되는 것부터 쓴다. HeyGen 의 목소리 · 아바타 · 생성 이미지는 돈이 든다. 처음 부르기 전에 `--plan` 으로 값을 확인해 알리고, 무료로 되는 방법과 함께 물은 뒤에 쓴다.
- 배경 음악은 `--bgm-mode retrieve` 를 붙여 부른다. 붙이지 않으면 로그인도 키도 없을 때 MusicGen 으로 만드는데, 그 모델은 비상업 조건(CC BY-NC 4.0)이라 회사 영상에 쓸 수 없다. 로그인하지 않으면 찾을 곳이 없으므로 음악 없이 만들고, 쓸 음원이 있는지 묻는다.
- 묶음 효과음은 넣지 않았다. 효과음은 원본이 Openverse 에서 찾아 받고, 못 찾으면 건너뛰었다고 알린다. 출처 목록 `CREDITS.md` 를 함께 넘긴다.
- `share`, `publish`, `cloud render` 는 파일을 HeyGen 서버로 올린다. 시킨 일이 아니면 하지 않는다. 회사 화면이나 고객 정보가 든 영상이면 올리기 전에 한 번 더 알린다.

## 끝내기

`check` 가 오류 없이 끝난 것만으로 다 됐다고 하지 않는다. 장면마다 `snapshot` 을 찍어 글자가 잘리거나 겹치지 않는지 보고, 뽑은 파일의 길이와 크기를 `ffprobe` 로 확인한다. 미리 보기 주소나 파일 경로, 길이, 가정한 것(음악, 비율, 예시 숫자)을 함께 알린다.

원본에는 다른 영상을 베껴 다시 만드는 스킬(reverse-any-video)과 틀로 연재하는 스킬(style-sampling)도 있다. HeyGen Pro 구독이 있어야 해서 넣지 않았다. 필요하면 https://github.com/heygen-com/hyperframes 에서 따로 설치한다.
