---
name: cartoon-short
description: Makes a vertical 3D animated short of about a minute with cartoon characters (three.js, Remotion) that tells a surprising true story, with its own script, voice, scenes and sound. Use it for a history short, a cartoon that explains an event, or a 3D short with characters. Not for an explainer that is not a character story (html-video), or a flat cartoon that plays in the browser (web-motion).
---

# 만화 3D 이야기 쇼츠

완성된 예시 하나(1831년 다리가 병사들 발맞춤에 무너진 이야기, 67초)의 소스를 고쳐 새 이야기를 만든다. 색, 외곽선, 빛, 카메라 값은 예시에 이미 맞춰져 있다. 새로 쓰는 것은 이야기, 마을 배치, 등장인물이다.

## 준비

- Remotion 프로젝트에 `three`, `@react-three/fiber`, `@react-three/postprocessing`, `postprocessing`, `@remotion/three` 를 넣는다. 원본에서 쓴 버전은 Remotion 4.0.290, three 0.175, fiber 9.1.2, react-postprocessing 3.0.4, postprocessing 6.37.2 다.
- `templates/bridge/` 를 `src/videos/<이름>/` 으로, `templates/scripts/` 를 `scripts/` 로 옮기고 `src/Root.tsx` 에 컴포지션을 등록한다. 소리 스크립트는 `templates/audio/` 에 있다(Python, numpy).
- 소품 모델(Kenney 의 CC0 `.glb`)은 넣지 않았다. 없으면 그 소품만 빠지고 나머지는 그려진다. 필요하면 https://kenney.nl 에서 받아 `public/bridge/kenney/` 에 둔다.
- 크롬 위치는 `REMOTION_BROWSER_EXECUTABLE`, 임시 폴더는 `REMOTION_TMP` 로 바꾼다. 묶음 파일이 렌더할 때마다 쌓여 디스크를 채우므로 남은 공간을 먼저 본다.

## 순서

`references/guide.md` 의 11단계를 따른다. 그 안에서 사용자에게 확인받는 곳은 둘이다.

1. **대본.** 사실과 출처를 대본 맨 위에 적고, 확인되지 않은 것은 사실처럼 말하지 않는다. 실제 인물이나 피해자가 있는 사건이면 웃음거리로 삼아도 되는 이야기인지 함께 묻는다. 한국어는 영어와 말 빠르기 단위가 달라 "초당 3.7단어" 를 쓰지 않는다. 소리 내어 읽은 시간으로 55~70초에 맞춘다.
2. **정지 화면.** 장면마다 한 장씩 뽑아 보여 준다. 전체 렌더는 몇 분에서 십몇 분이 걸리므로 그 뒤에 한다.

목소리 파일과 단어 시각이 정해진 다음에 장면 시각을 짠다. 소리는 화면 시각을 굳힌 뒤에 만든다. 순서를 바꾸면 둘 다 다시 만들게 된다.

## 지킬 것

- 이야기, 캐릭터, 장면은 직접 만든다. 다른 채널의 캐릭터나 장면을 베끼지 않는다. `references/reports/` 의 수치는 선 굵기, 밝기, 카메라 속도의 목표값으로만 쓴다.
- 지침 끝의 "Readability traps" 를 새 장면마다 확인한다. 그네 줄을 하나로 그리면 목을 맨 것처럼 보이는 식의 실제 실수 목록이다.
- 다 뽑으면 `short_qa.py` 로 검은 화면, 멈춘 화면, 소리 크기를 프레임마다 확인한다.

Remotion 은 별도 라이선스다. 개인과 직원 3명까지의 조직은 무료고, 그보다 큰 회사는 유료 라이선스가 필요하다. 현재 조건은 https://github.com/remotion-dev/remotion/blob/main/LICENSE.md 에서 확인하게 한다.
