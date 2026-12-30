---
name: plan-to-tickets
description: Questions a plan until everything undecided in it is settled, then splits the settled plan into tickets that can each be finished and shown, and puts them in the issue tracker with what blocks what. Use it when the user wants a plan questioned for holes, wants to know what to decide before building, wants a spec split into tickets or Linear issues, or asks in what order to build. Not for writing a design document or pointing out decisions missing from one (tech-spec), gaps in a research or strategy document (research-doc-review), prompts for subagents (agent-contracts), creating or updating a single issue, or schedules and assignees.
---

# 계획을 티켓으로

| 일 | 읽을 파일 |
|---|---|
| 정하지 않은 것을 캐물어 계획을 굳히기 | `references/interview.md` |
| 굳은 계획을 티켓으로 쪼개 올리기 | `references/tickets.md` |

티켓으로 쪼개 달라는 요청에서 결과를 바꿀 결정이 비어 있으면, 그 결정만 먼저 묻고 쪼갠다. 처음부터 끝까지 캐묻는 것은 사용자가 그렇게 해 달라고 할 때 한다.

## 캐물을 때

- 코드, 문서, 이슈에서 찾을 수 있는 사실은 묻지 않고 찾는다. 사용자에게는 결정만 묻는다.
- 지금 답할 수 있는 질문만 한 번에 낸다. 앞 질문의 답에 달린 질문은 다음 번으로 미루고, 미룬 것이 있다고 알린다.
- 질문마다 권하는 답과 그 까닭을 붙인다. "네" 라고만 답해도 권하는 답이 골라지게 묻는다.
- 되물을 수 없는 자리면 권하는 답으로 정하고, 사용자가 뒤집을 수 있게 정한 것과 뒤집으면 바뀌는 것을 목록으로 남긴다.

## 쪼갤 때

- 티켓 하나는 화면이나 API 에서 끝까지 도는 얇은 한 줄기다. "DB 작업", "프런트 작업" 처럼 층으로 나누지 않는다.
- 호출하는 곳이 많은 이름이나 타입 바꾸기는 줄기로 나누지 않는다. 새것을 옆에 더하고, 쓰는 곳을 묶음으로 옮기고, 옛것을 지우는 순서로 나눈다.
- 막는 관계는 앞 티켓이 없으면 정말 시작할 수 없을 때만 건다. 지금 바로 시작할 수 있는 티켓이 무엇인지 함께 알려 준다.
- 완료 조건은 만든 사람이 아닌 사람도 되는지 안 되는지 가를 수 있게 쓴다.

## 올릴 때

- 나눈 목록을 보여 주고 승인을 받은 뒤에 만든다. 막는 티켓부터 만들어 진짜 번호로 잇는다.
- 만들기 전에 같은 일을 하는 이슈가 있는지 찾는다. 있으면 새로 만들지 말고 어떻게 할지 묻는다.
- 남에게 배정된 이슈의 상태, 담당자, 본문은 바꾸지 않는다. 이슈 번호를 넣은 브랜치나 PR 이 그 이슈를 저절로 완료로 옮기는 트래커가 많으니, 남의 이슈 번호를 브랜치와 PR 제목에 쓰지 않게 알린다.
- 라벨, 담당자, 기한은 사용자가 말했거나 트래커에 이미 정해진 것만 넣는다.
- 중간에 실패하면 멈추고, 만들어진 것과 남은 것을 번호로 알린다. 처음부터 다시 만들면 이슈가 겹친다.
