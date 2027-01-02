---
name: revenue-blog
description: Picks topics for a blog that earns from ads or affiliate fees by real search demand for each country and platform, splits the work between AI and the person within the platform's terms, and decides from the money left over whether to go on. Use it to start or plan such a blog (Naver Blog, Tistory, WordPress), to choose topics and keywords, when the user wants to automate writing or publishing with AI, to expand into another language, or when the user asks whether to follow someone's income claim. Not for short copy such as banners and push messages (copy-with-evidence), vertical video (short-form-video), polishing a finished text (writing), or a blog that is not meant to earn, such as a company tech blog.
---

# 수익형 블로그

수요는 데이터로 찾고, 글의 가치는 직접 겪은 것으로 만들고, 계속할지는 남는 돈으로 정한다. 요청받은 것부터 답하고, 아래에서는 그 답에 필요한 것만 쓴다.

## 자동화해도 되는 선

AI 로 **쓰는 것**과 프로그램이 대신 **로그인하고 올리고 검색하는 것**은 다른 문제다. 자동화를 부탁받으면 이것부터 가른다.

| 플랫폼 | AI 에 맡겨도 되는 것 | 사람이 하는 것 |
|---|---|---|
| 네이버 | 사용자가 캡처하거나 내려받아 준 자료의 분석, 자료 조사, 초안 | 로그인, 데이터랩과 크리에이터 어드바이저 열기, 검색, 발행, 고쳐서 다시 발행 |
| 워드프레스, Blogger | 위의 것에 더해, 공식 API 로 초안 올리기 | 읽고 고친 뒤 발행 |
| 그 밖 | 초안까지 | 약관에서 「자동」, 「봇」, 「automated」를 찾아보고 나머지를 정한다 |

- 네이버 약관(2026-10-01 적용)은 허락 없이 자동화된 수단으로 로그인, 게시물 게재, 게시물 수집, 특정 검색어 검색, 검색 결과 클릭을 하는 것을 금지한다. 몇 편부터라는 조건이 없다. 네이버가 AI 브라우저도 여기 드는지 밝힌 적은 없고, 2026년 10월부터 AI 브라우저로 돌리다 제한됐다는 경험담이 있다. 계정을 잃으면 쌓은 글과 수익이 함께 없어지므로 넣지 않는 쪽으로 잡는다. ([조항을 옮겨 정리한 글](https://neonomadj.com/aside-naver-blog/))
- 네이버는 2026년 9월부터 새 글을 몇 분 안에 평가해 저품질을 검색에서 내린다. 적용 앞뒤 2주를 견주면 상위 10위 안의 저품질 블로그 글이 92% 줄었다(네이버 자체 판정). AI 를 써도 경험, 전문성, 독창적인 정보가 있으면 좋은 글로 보고, AI 로 만든 그림을 넣은 글을 저품질의 예로, 직접 찍은 사진과 체험 후기를 고품질의 예로 들었다. ([조선일보 2026-12-09](https://m.news.nate.com/view/20261209n02910))
- 구글은 가치를 더하지 않고 많은 페이지를 만들면 사람이 썼든 AI 가 썼든 [스팸](https://developers.google.com/search/docs/essentials/spam-policies)으로 본다. 여러 주제를 자동화로 찍어 내는 것, 뜬다는 이유만으로 쓰는 것은 [경고 신호](https://developers.google.com/search/docs/fundamentals/creating-helpful-content)로 꼽는다.

여기 적은 날짜에서 석 달이 넘었으면 링크를 다시 열어 보고 답한다.

## 주제를 고르는 순서

1. **쓸 사람이 직접 아는 것을 적는다.** 해 봤거나, 가 봤거나, 사서 써 봤거나, 일로 하는 것.
2. **그 안에서 수요를 세 가지로 본다.** 하나만 보면 틀린다.

   | 볼 것 | 네이버 | 구글 | 다른 나라 |
   |---|---|---|---|
   | 언제 찾나 | 데이터랩 | Google Trends | 중국 바이두 지수, 러시아 Yandex Wordstat |
   | 정확히 무엇을 묻나 | 자동완성, 연관 검색어 | `scripts/demand.py` | `scripts/demand.py` |
   | 내 글에 어떻게 들어오나 | 크리에이터 어드바이저 | Search Console | 그 플랫폼의 통계 |

   ```bash
   python3 <이 스킬>/scripts/demand.py KR=캠핑의자 "JP=キャンプ 椅子" --deep   # 자동완성
   python3 <이 스킬>/scripts/demand.py --rising KR JP                          # 지금 뜨는 검색어
   ```

   자동완성은 찾는 사람이 있다는 것만 알려 준다. 몇 명인지, 얼마나 치열한지는 모른다고 적는다. 뜨는 검색어는 대부분 사건과 연예인이라 1번과 겹치는 것만 쓴다.
3. **후보마다 세 칸을 채운다.** 하나라도 비면 뒤로 미룬다.
   - 내가 더할 것: 지금 상위에 있는 글에 없는, 내 사진 · 잰 값 · 실패담
   - 들어올 길: 검색이면 묻는 말에 첫 문단에서 답한다. 메인이나 추천이면 제목과 첫 화면이 일한다. 한 글로 둘 다 노리지 않는다
   - 돈이 나는 곳: 광고, 제휴 판매, 내 상품이나 서비스. 조회수가 많아도 살 것이 없는 말(뜻, 짤, 날짜)은 광고뿐이다

## 초안

겪은 일은 지어내지 않는다. 사람만 채울 수 있는 자리는 `[직접: 비 오는 날 신은 사진과 미끄러진 자리]` 처럼 무엇이 필요한지까지 적어 비워 두고, 하나라도 남아 있으면 「발행 불가」라고 적는다. 채워 달라고 할 것이 하나도 없는 글이면 누구나 쓸 수 있는 글이니 주제를 다시 고른다.

제휴 링크나 협찬이 있으면 맨 앞에 밝힌다.

- 한국: 제목이나 첫 부분. 「수수료를 받을 수 있음」 같은 조건부 표현은 인정하지 않는다. 「이 글의 링크로 사면 글쓴이가 수수료를 받습니다」 처럼 쓴다. ([공정위, 2024-12-01 시행](https://eiec.kdi.re.kr/policy/materialView.do?num=259681))
- 미국: 링크 가까이, 눈에 띄게. 「affiliate link」 만으로는 모자란다. 「I get commissions for purchases made through links in this post」 를 쓴다. ([FTC](https://www.ftc.gov/business-guidance/resources/ftcs-endorsement-guides-what-people-are-asking))
- 다른 나라는 그 나라 규정을 찾아보고 적는다.

## 다른 나라로 넓힐 때

글을 번역하지 않고 수요부터 다시 찾는다. 같은 물건도 묻는 것이 다르다. 2026-12-29 에 캠핑의자를 넣으니 한국은 렌탈 · 버리는법, 일본은 コンパクト · 軽量, 미국은 with canopy · near me 가 나왔다. 답할 때는 이 예를 옮기지 말고 사용자의 낱말로 `demand.py` 를 돌린 결과를 보인다. 그 나라 사람이 쓰는 말, 살 수 있는 물건과 제휴사, 규격, 대가 표시는 나라마다 새로 정하고, 직접 찍은 사진과 잰 값만 옮겨 쓴다.

## 돈

구독료와 들인 시간까지 뺀 돈으로 본다. 시작할 때 그만둘 날짜와 금액을 정한다. 광고 단가표는 출처마다 몇 배씩 다르니, 계산에 넣은 단가가 가정임을 적고 첫 달 실적으로 바꾼다.

## 수익 인증과 비결 영상을 볼 때

- 잔액은 한 달 수익이 아니라 쌓인 돈이다. 「최근 지급액」이 있으면 대개 전부터 수익이 있던 블로그다. 애드포스트는 지난달 말 잔액을 다음 달에 준다.
- 주소를 받았으면 영상만 보지 말고 설명 글도 읽는다. 영상에 없던 「구독료가 더 나온다」, 「비추천」이 설명에 있기도 하다. `short-form-video` 의 `watch.py` 가 말과 화면을 뽑아 준다.
- 가져올 것(볼 자료, 순서)과 가져오지 않을 것(금액 기대, 위의 선을 넘는 방법)을 나눠 답한다.
