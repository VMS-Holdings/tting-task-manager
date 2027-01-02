---
name: motion-references
description: Finds references for motion in app screens, animated websites and product videos on a fixed list of sites, reads the clip frame by frame and in numbers, and turns it into values to use on your own screen (trigger, states, durations, order). Use it to choose or build motion for a button, transition, onboarding, loading or scroll, or a small delight or easter egg, when the user gives the address or file of a clip and asks how it moves, and to find examples of motion design. Not for planning or making a Reels, Shorts or TikTok video (short-form-video), building a new landing page or site (motionsites-web-builder), checking a finished screen or finding ready-made figures, components and templates (design-checks), still design such as logos, colors and fonts, or animated diagrams for a document.
---

# 움직임 레퍼런스

움직임은 글로 된 설명이나 썸네일로는 알 수 없다. 사이트에서 두세 개를 고르고, 고른 영상을 `scripts/watch.py` 로 펼쳐 프레임을 직접 본 다음 값을 정한다.

## 어디서 찾나

| 만들 것 | 사이트 | 찾는 길 | 거기 있는 것 |
|---|---|---|---|
| 앱의 버튼, 제스처, 전환, 온보딩, 로딩, 빈 화면 | [60fps.design](https://60fps.design) | 주소 이름이 곧 설명이다. `curl -s https://60fps.design/sitemap.xml \| grep -oE 'shots/[a-z0-9-]*hold[a-z0-9-]*'` 처럼 영어 낱말로 거른다. 같은 뜻을 함께 넣는다(`(hold|long-press|commit)`, `(sheet|modal|drawer)`). `/appsites/` 는 앱 소개 페이지, `/snippets/` 는 코드가 딸린 것 | 실제 앱을 녹화한 영상과 한 줄 설명 |
| 작은 재미, 이스터에그, 404, 눌렀을 때의 반응 | [designspells.com](https://www.designspells.com) | 첫 화면에 최근 20개와 태그가 있다. 태그로 거른 목록은 브라우저에서만 나온다. `curl` 은 429 로 막히니 웹 읽기 도구나 브라우저로 연다 | 짧은 영상과 제목. 설명 글은 없다 |
| 움직이는 웹사이트, 랜딩, 배경 | [motionsites.ai](https://motionsites.ai) | `/dashboards` `/3d-websites` `/backgrounds` `/sections` `/gradients`, 하나는 `/design/<이름>` | 미리보기 영상. `License Free` 인 것은 프롬프트까지. 사이트를 만드는 일이면 `motionsites-web-builder` 로 간다 |
| 제품 소개 영상, 글자 모션, 차트 · 도식이 움직이는 영상 | [prompt-motion.com](https://prompt-motion.com) | `curl -s https://prompt-motion.com/llms.txt` 한 장에 250여 개의 제목과 주소가 다 있다. 거기서 거른다. 주제별은 `/tags/product-ui` `phone` `charts` `diagrams` `kinetic-type` `shapes` `characters` `photos` `music` `code` | 영상과, 그것을 만든 프롬프트 전문(길이, 구간별 시간, 금지 목록) |

- 60fps(월 29달러)와 MotionSites(로그인, 유료 요금제면 전부)는 MCP 가 있다. 이 세션에 `60fps_search_shots` 나 `search_prompts` 도구가 보이면 그것부터 쓴다. 없으면 위의 길로 충분하니 가입을 권하지 않는다.
- 네 곳 모두 자기 작업에 참고하는 것은 되고, 모아서 내려받거나 다시 올리는 것은 안 된다. 목록은 한 번 받아 거르고, 여는 것은 고른 두세 개로 그친다.
- 사용자가 다른 모음 사이트를 알려 주면 써 보고 맞는 길을 찾아 이 표에 한 줄 더한다.

## 고른 것을 본다

```bash
uv run <이 스킬>/scripts/watch.py <주소나 파일> --out <임시 폴더>
uv run <이 스킬>/scripts/watch.py <같은 주소> --out <같은 폴더> --from 1.0 --to 2.0 --crop 340,1660,1040,200
```

네 사이트의 항목 주소, 릴스 · 쇼츠 · 유튜브 주소, 영상 파일을 그대로 받는다.

1. 첫 줄로 전체를 시트로 펼쳐, 어느 구간의 어느 자리가 핵심인지 고른다. 버튼처럼 작은 것은 이 시트에서 글자가 흐려지는 것까지는 안 보인다.
2. 둘째 줄로 그 구간, 그 자리(원본 픽셀 x,y,너비,높이)만 프레임마다 펼친다. 움직인 양과, 첫 프레임과 달라진 곳의 상자가 프레임마다 나온다.
3. **움직인 양**으로는 언제 시작해서 언제 멈추는지를 본다. 글이 바뀌거나 빛이 섞이면 이징은 이것으로 알 수 없다.
4. **이징은 상자의 가장자리나 너비가 어떻게 가는지로 읽는다.** 고르게 가면 linear, 처음에 많이 가면 ease-out, 나중에 많이 가면 ease-in, 목표를 넘었다 돌아오면 스프링이다. 첫 프레임과 견주는 값이라, 여러 움직임이 겹치면 먼저 끝나는 것이 멈춘 다음부터 재고 글자가 없는 띠만 자른다. 스프링은 넘어간 최댓값과 그때의 초를 `scripts/spring.py --peak 0.23 --over 1.09` 에 넣으면 CSS `linear()` 와 SwiftUI 값이 나온다.

한 프레임보다 잘게는 알 수 없다. 60fps.design 의 녹화 가운데는 15fps(한 프레임 0.07초)인 것도 있으니 첫 줄에 나온 fps 를 보고 오차를 같이 적는다. 받은 영상은 일이 끝나면 지운다.

## 값으로 옮긴다

레퍼런스마다 주소와 앱 이름, 시작 동작, 상태(화면에 보인 글까지), 구간마다 걸린 초와 이징, 무엇이 먼저이고 얼마 뒤에 무엇이 오는지, 내 화면의 어디에 쓸지를 적는다. 프레임에서 잰 값과 짐작한 값(소리, 진동, 영상에 안 나온 순간)을 갈라 쓴다.

- 끝까지 간 장면만 있고 중간에 손을 떼거나 되돌리는 장면이 없는 영상이 많다. 그 순간이 필요하면 그것이 담긴 항목을 하나 더 고른다.
- 바탕은 하나로 하고 모자란 순간만 다른 것에서 채운다. 어디서 무엇을 가져왔는지 밝힌다. 찾아 달라고만 했으면 두세 개를 펼친 그림과 함께 보여 주고 고르게 한다.
- 가져오는 것은 움직임의 구조다. 로고, 문구, 아이콘, 색은 우리 것으로 하고, 디자인 시스템에 시간과 이징 토큰이 있으면 가장 가까운 것으로 맞춘다.
- 만든 것도 60fps 로 녹화해 같은 `watch.py` 로 펼쳐 레퍼런스와 견준다.
