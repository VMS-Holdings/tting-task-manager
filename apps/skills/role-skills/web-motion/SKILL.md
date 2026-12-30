---
name: web-motion
description: Makes motion graphics that play and loop as soon as a browser opens them, in one index.html (Bang Motion, GSAP). Use it for a web opener, a logo animation, a channel intro, animated type, a satellite map explainer, or a flat cartoon explainer on the web. Not when the result is an MP4 file (html-video), for building a website or a screen people operate (motionsites-web-builder, design-checks), or for documents and charts to read.
---

# 브라우저에서 재생되는 모션 그래픽

두 번 눌러 열면 재생되고, 끝나면 처음부터 다시 도는 `index.html` 하나를 넘긴다. CSS 와 JS 는 파일 안에 적고 GSAP 과 글꼴만 CDN 에서 받는다. 재생 버튼은 두지 않는다. 주소 뒤에 `?debug=1` 을 붙이면 시간을 끌어 볼 수 있다.

원본 지침은 인도네시아어다. 아래가 핵심이고, 자세한 것은 필요한 파일만 연다.

## 법칙

1. **슬라이드가 아니라 영상이다.** 제목, 부제, 본문, 배지를 쌓은 장면을 페이드로 넘기면 발표 자료로 보인다. 한 장면의 글은 큰 문장 하나와 이름표 하나까지다. 장면은 카메라나 세상이 움직여서 바뀐다. 처음부터 끝까지 이어지는 것(주인공 하나 또는 카메라가 훑는 한 세상)이 있어야 한다.
2. **같은 시각이면 같은 그림이다.** 보이는 모든 것은 `tl.time()` 으로 계산한다. `Date.now()`, `Math.random()` 을 쓰지 않는다. 그래야 시간을 끌어 볼 수 있고 프레임으로 뽑을 수 있다.
3. **모양은 주제에서 나온다.** 시작 파일의 회색과 시스템 글꼴은 자리 표시다. 색은 브랜드에서 가져오고 어디서 왔는지 적는다. 어두운 배경에 파란 빛을 기본으로 삼지 않는다. 참고 영상에서는 박자만 가져오고 색, 글꼴, 배치, 문구는 가져오지 않는다.
4. **글자는 살아 있고 배경은 물러난다.** 글자 밑 배경은 아주 어둡거나 아주 밝게 두고, 글자보다 밝은 배경을 두지 않는다. 짧은 문구에 마침표를 붙이지 않는다.

## 순서

1. 비율, 길이, 소리가 있는지 중 요청에서 알 수 없는 것만 한 번에 묻는다. 따로 말이 없으면 16:9, 소리 없음이다.
2. 코드보다 먼저 **짧은 계획**을 보여 주고 확인받는다: 느낌 세 낱말, 색과 그 출처, 글꼴, 배경의 움직임, 되풀이할 동작 하나, `초 | 장면 | 문장 | 화면` 표. 한글이 나오면 한글이 있는 글꼴을 고른다.
3. 종류에 맞는 시작 파일을 복사해 고친다.
4. 장면이 시작하는 때, 글이 나오는 때, 바뀌는 때를 6~20장 찍어 직접 본다. `scripts/snap.mjs` 를 작업 폴더로 복사하고 거기서 `npm i puppeteer` 를 한 뒤 `node snap.mjs shots 1 3.5 8` 로 부른다. 스킬 폴더에서 바로 부르면 puppeteer 를 찾지 못한다. 글이 잘렸는지, 겹쳤는지, 아직 슬라이드 같은지 본다.
5. `index.html` 과 `assets/` 폴더를 넘긴다. MP4 는 달라고 할 때만 같은 방법으로 `scripts/export-frames.mjs` 를 쓰고 ffmpeg 로 묶는다. 처음부터 MP4 가 목적이면 `html-video` 가 낫다.

| 만들 것 | 시작 파일 (`assets/`) | 읽을 것 (`references/`) |
|---|---|---|
| 오프너, 홍보, 로고, 글자 애니메이션 | `starter-opener.html` | `opener-konsep.md`, `techniques.md` |
| 설명: 오려 붙인 그림, 사진 기사, 상품 목록, 손그림 | `starter-explainer-kartun.html`, `-jurnalisme`, `-katalog`, `-sketsa` | `explainer.md` |
| 설명: 한 주인공이 계속 움직임 | `starter-explainer.html` | `explainer.md` |
| 설명: 인물이 나오는 만화 | `starter-explainer-panggung-lentur.html` | `kartun-lentur.md`, `kartun-panggung.md` |
| 설명: 위성 지도 | `starter-explainer-peta.html` | `peta-satelit.md`(지도 자료를 받아야 재생된다. `scripts/peta-siapkan.py` 에 `--rencana` 를 붙여 받을 크기를 먼저 보고 알린다. 출처 표시를 화면에 남긴다) |

만들기 전에 `references/anti-ppt.md` 를 읽는다. 넘기기 전 점검표와 자주 겪는 문제는 `references/guide.md` 의 "Checklist" 와 "Jebakan" 에, 파일을 나누는 방법은 `references/architecture.md` 에 있다. 원본 지침에 이름만 나오는 말하는 영상 편집, After Effects, 이미지 생성 캐릭터 자료는 넣지 않았다. 말하는 영상은 `talking-head-edit` 을 쓴다.
