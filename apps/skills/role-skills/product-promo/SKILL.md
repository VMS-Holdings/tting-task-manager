---
name: product-promo
description: Makes a cinematic promo video of a web or app product from captures of its real screens with a moving camera (video-shotcraft, Remotion), choosing scenes from 124 shot cards and finished templates. Use it for a service introduction, a polished product demo, a SaaS launch video, or a promo for a landing page. Not for a video made of text and shapes without captures or a simple launch video of a few scenes (html-video), or promotional copy only (copy-with-evidence).
---

# 제품 홍보 영상

지침은 중국어 원본이고 `references/` 에 있다. 샷 카드, 데모 소스, 템플릿은 커서 스킬에 넣지 않았다. 일을 시작할 때 받는다(약 85MB).

```bash
"<이 스킬 폴더>/scripts/fetch.sh" ./shotcraft      # UPSTREAM 에 적힌 커밋을 받는다
```

원본 지침에 나오는 샷 카드(`references` 밑의 `shots/` 와 `sequences/`), `demos/`, `template/`, `assets/`, `workbench/`, `gallery/` 는 모두 받은 폴더 안의 것이다.

## 먼저 정하기

제품을 읽기만 하면서 잠깐 살펴본 뒤(무엇을 하는지, 주요 화면, 보여 줄 수 있는 상태, 노출되면 안 되는 자료) 셋 중 하나를 추천하고 사용자가 고르게 한다. 이미 골랐으면 묻지 않는다.

1. **템플릿**: 완성된 영상의 화면과 문구만 바꾼다. 빠르고 결과가 예측된다. 받은 폴더의 `template/TEMPLATE.md` 를 따른다.
2. **맡기기**: 알아서 끝까지 만든다. `references/pipeline.md` 를 따른다.
3. **함께**: 제품 요약, 방향, 장면, 콘티를 단계마다 확인받는다. `references/guided-free-creation.md` 를 따른다.

움직이는 견본은 https://vincentwei1021.github.io/video-shotcraft/library.html 에서 볼 수 있다. 사용자가 카드 이름을 고르면 그 장면을 쓴다.

## 지킬 것

- 제품 화면은 실제 화면을 캡처한다. 고객, 개인, 사내 자료는 캡처하기 **전에** 가짜 자료로 바꾼다. 찍은 뒤 가리면 한 프레임이 샌다.
- 글꼴, 색, 간격은 제품에서 가져온다. 템플릿과 카드에서는 카메라 움직임과 박자만 가져온다.
- 카드를 쓸 때는 카드 글만 보고 새로 짜지 않는다. 카드가 가리키는 데모 소스를 읽고 고친다. 데모에 든 원작자의 로고와 문구는 바꾼다.
- 한 장면에 움직임은 하나만 둔다. 중요한 글자가 자리 잡으면 1초쯤 멈춘다.
- 음악 박자에 맞추는 영상은 `references/music-beat-sync.md` 로 박자를 먼저 잰 다음 콘티를 짠다.
- 효과음을 Freesound 에서 받으면 라이선스와 출처 목록을 함께 남긴다.

넘기기 전에 `references/final-review.md` 를 만들지 않은 쪽(새 에이전트)이 보게 한다. 전체 지침과 읽을 때는 `references/guide.md` 의 표에 있다.

## 라이선스

이 스킬의 원본은 Apache-2.0 이지만 영상을 뽑는 Remotion 은 별도 라이선스다. 개인과 직원 3명까지의 조직은 무료고, 그보다 큰 회사는 유료 라이선스가 필요하다. 회사 일이면 시작할 때 알리고 https://github.com/remotion-dev/remotion/blob/main/LICENSE.md 에서 현재 조건을 확인하게 한다.
