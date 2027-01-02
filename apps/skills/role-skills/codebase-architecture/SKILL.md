---
name: codebase-architecture
description: Finds shallow modules and leaking boundaries in a codebase, lists candidates for restructuring on one HTML page with before and after diagrams, and settles the interface of the chosen module by comparing several designs. Use it to decide where to refactor and in what order, when one change means opening many files, when code is hard to test, or when you design a module interface. Not for the design document of a new feature (tech-spec), a before/after page of a finished change (asis-tobe), whether code can be deleted (evidence-verdicts), blocking repeated findings with lint (pr-workflow), renames, tidying one function, or server and cloud layout.
---

# 코드 구조 고치기

작은 인터페이스 뒤에 많은 일을 숨긴 모듈로 코드를 모으는 일을 맡는다. 고칠 후보를 찾아 보여 주는 데까지 하고, 사용자가 고르기 전에는 코드를 바꾸지 않는다.

| 일 | 읽을 파일 |
|---|---|
| 레포에서 고칠 후보 찾기 | `references/improve.md` 를 끝까지. 용어는 `references/vocabulary.md`, 보고서 모양은 `references/html-report.md` |
| 모듈 하나를 어떻게 합치거나 나눌지, 테스트를 어디에 걸지 | `references/vocabulary.md`, `references/deepening.md` |
| 인터페이스 안을 여러 개 뽑아 견주기 | `references/design-it-twice.md` |

## 한국어로 쓸 때의 용어

자료의 영어 용어는 아래 말로만 옮긴다. 결과물에 처음 나올 때 뜻을 한 번 풀어 쓴다.

| 자료 | 쓰는 말 | 뜻 |
|---|---|---|
| module | 모듈 | 인터페이스와 구현이 있는 것. 함수 하나부터 패키지까지 |
| interface | 인터페이스 | 부르는 쪽이 알아야 하는 모든 것. 타입뿐 아니라 순서, 오류, 설정, 성능까지 |
| deep / shallow | 깊은 / 얕은 | 인터페이스가 작고 하는 일이 많으면 깊고, 둘이 비슷하면 얕다 |
| seam | 이음새 | 그 자리를 고치지 않고 동작을 갈아 끼울 수 있는 곳 |
| adapter | 어댑터 | 이음새에 끼우는 구현 |
| locality | 한곳에 모임 | 고칠 일과 버그가 한 모듈에 모이는 정도 |
| leverage | 지렛대 | 인터페이스 하나를 배워 얻는 기능의 양 |

## 후보를 고르는 기준

- 최근에 자주 바뀐 곳부터 본다. 커밋 기록에서 센 횟수를 후보마다 적는다. 오래 바뀌지 않은 곳은 얕아도 뒤로 둔다.
- 모듈마다 지웠다고 생각해 본다. 복잡함이 사라지면 그냥 넘겨주기만 하던 모듈이고, 부르는 곳마다 다시 생기면 제 몫을 하던 모듈이다. 어느 쪽인지 근거를 파일 이름으로 적는다.
- 구현이 하나뿐인 이음새는 새로 만들자고 하지 않는다. 운영과 테스트처럼 둘 이상이 실제로 갈릴 때만 만든다.
- 레포에 남은 결정 기록과 어긋나는 후보는 그 기록을 밝히고, 다시 열 만한 까닭이 있을 때만 넣는다.

파일을 만들 수 없거나 후보 하나만 물었으면 HTML 을 만들지 않고 글로 답한다. 고른 후보를 티켓으로 쪼개 달라고 하면 `plan-to-tickets` 를 연다. 이 스킬들의 이름과 파일은 사용자에게 줄 글에 쓰지 않는다.
