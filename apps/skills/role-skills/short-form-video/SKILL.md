---
name: short-form-video
description: Makes a vertical video for Reels, Shorts or TikTok from the script to Korean narration, captions, moving screens and a finished MP4. Use it to plan or make a new short, when the user gives the address of a short that did well and asks how it was made or wants one like it, to fix the script, speaking speed, captions or first screen of a short that is already made, and to choose between Claude Motion, HyperFrames and Remotion. Not for finding examples of motion for an app or website (motion-references), short promotional copy only (copy-with-evidence), cutting mistakes from a recording of a person speaking (talking-head-edit), a 3D story with cartoon characters (cartoon-short), editing a long horizontal lecture, slides, or animated diagrams for a document.
---

# 숏폼 영상

말이 시계다. 대본을 먼저 확정하고, 그것을 읽은 소리에서 시각을 얻어 자막과 장면을 건다. 장면부터 그리면 말과 어긋난다.

## 무엇으로 만드나

| 상황 | 도구 |
|---|---|
| 이 컴퓨터에서 한국어 내레이션까지 자동으로 | HyperFrames + 이 스킬의 스크립트. 아래 순서대로 한다 |
| Claude 앱에서 말로 고쳐 가며 짧은 모션 하나 | Claude Motion. 앱의 Output → Motion 또는 `/motion`. **Team · Enterprise 요금제에서만** 열리고 음성 파일은 못 올린다. Claude Code 에서 쓰는 스킬이 아니다. [공식 안내](https://support.claude.com/en/articles/17454997-get-started-with-claude-motion) |
| 이미 Remotion 으로 짜 둔 레포 | 그대로 Remotion. 4명 이상인 회사는 [유료 라이선스](https://www.remotion.dev/docs/license/pricing)가 필요하니 새로 시작할 때는 고르지 않는다 |
| 얼굴이 나오는 촬영본이 있다 | `npx hyperframes init <폴더> --video <파일>` 로 촬영본을 깔고 자막과 자료 화면을 얹는다. 구성은 `references/structure.md` 의 「말하는 얼굴」 |

HyperFrames 는 Node 22 와 ffmpeg, 내레이션은 Apple Silicon 맥과 `uv` 가 있어야 한다.

## 순서

1. **참고 영상이 있으면 먼저 본다.** `uv run <이 스킬>/scripts/watch.py <주소나 파일> --out <임시 폴더> --words ko` 가 프레임 시트, 화면이 바뀐 시각, 음량, 말 속도, 받아쓴 말을 낸다. 시트를 열어 구성을 표로 옮긴다. 사용자가 분석만 물었으면 그 표로 답하고 끝낸다. 도구나 제작 방식은 화면에서 보이는 근거까지만 말한다.
2. **대본을 쓴다.** `references/structure.md` 에 잘 된 영상 세 편을 잰 구성과 길이별 음절 수가 있다. 내용에 넣을 사실과 숫자는 출처를 확인하고 기준일을 적는다.
3. **콘셉트 하나와 색을 정한다.** 화면 전체가 하는 일을 한 문장으로 쓴다(예: 배경이 저장 공간이고, 지울 때마다 수위가 내려간다). 본보기가 필요하면 `motion-references` 로 [prompt-motion.com](https://prompt-motion.com) 에서 비슷한 영상을 찾아 본다.
4. **만든다.** `references/build.md` 를 읽고 한다.
   ```bash
   bash <이 스킬>/scripts/start.sh <폴더>        # 프로젝트와 글꼴
   uv run <이 스킬>/scripts/voice.py script.json  # 폴더 안에서. 내레이션, 자막, 시간표, 효과음
   # compositions/<장면>.html 과 index.html 에 화면을 그린다
   bash <이 스킬>/scripts/render.sh .             # 점검, 영상, 음량, 결과 시트
   ```
   `script.json` 의 칸은 `voice.py --help` 에 있다. 대본을 고치면 `voice.py` 를 다시 돌린다. 시각은 저절로 따라온다.
5. **결과 시트를 연다.** `renders/look/` 의 그림에서 첫 프레임, 글자끼리 겹친 곳, 비어 있는 화면, 예고 없이 미리 보이는 것을 찾아 고친다.
6. 완성 파일(`final.mp4`)과 함께, 화면 속 숫자의 출처와 지어낸 예시, 직접 들어 봐야 할 발음(영어 이름, 숫자)을 한두 줄로 알린다. 소리는 재기만 했지 듣지 못했다.

대본만 부탁받았으면 2번까지만 하고, 문장마다 화면에 무엇이 보이는지를 나란히 적어 준다.

## 베끼지 않는 것

참고 영상에서 가져오는 것은 구성, 길이, 박자다. 캐릭터, 로고, 문구, 목소리, 화면 자료는 가져오지 않는다. 실제 회사나 사람의 화면을 보여 주면 출처를 적고, 만든 화면이면 「예시」라고 적는다.
