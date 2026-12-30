---
name: bug-diagnosis
description: Pins down a bug of unknown cause with one command that reproduces it, narrows it to the cause, and blocks it with a regression test after the fix. Use it when reading the code does not explain the failure, when a fixed bug comes back, when a bug or test fails only sometimes, when something that worked in an older version broke, or when code became slow. Not for judging a live incident from metrics, alerts and logs (evidence-verdicts), a web page that breaks only on a phone (mobile-web-inspect), one customer's inquiry (customer-comms), errors whose message already names the line to fix, lint and type errors, or building a new feature.
---

# 버그 추적

증상은 아는데 원인을 모르는 코드 버그를 맡는다. 오류 문구가 고칠 줄을 가리키고 한 번 돌려 확인되면 이 절차를 밟지 않고 바로 고친다.

시작하기 전에 `references/loop.md` 를 끝까지 읽는다. 재현 루프 만들기, 줄이기, 가설, 계측, 고치기, 치우기의 여섯 단계가 거기 있다. 사람이 눌러야만 재현되면 `scripts/hitl-loop.template.sh` 를 복사해 그 사람이 할 일로 고쳐 쓴다.

## 순서에서 양보하지 않는 것

- 사용자가 말한 바로 그 증상에서 실패하는 명령을 한 번 돌려 보기 전에는 원인을 단정하지 않는다. 사용자가 원인을 짚어 주었어도 가설 하나로 넣고 똑같이 확인한다.
- 가설은 셋에서 다섯을 한꺼번에 세우고, 맞다면 무엇이 달라질지를 가설마다 적는다. 그 예측을 가르는 계측만 넣는다.
- 고치기 전에 회귀 테스트가 실패하는 것을 본다. 버그가 난 호출 모양 그대로를 시험할 자리가 없으면 얕은 테스트로 때우지 않고, 자리가 없다는 것을 결과에 적는다.
- 운영 환경에 로그나 계측을 넣어야 재현되면 먼저 사용자에게 묻는다.

## 명령을 돌릴 수 없을 때

도구가 없거나 재현 환경에 닿지 못하면 원인을 찾았다고 쓰지 않는다. 사용자가 돌릴 재현 명령, 지금 가진 단서로 세운 가설의 순위, 가설을 가르는 확인 하나씩을 준다. 어느 결과가 나오면 어느 가설이 남는지도 적는다.

## 결과에 적을 것

원인과 고친 곳을 먼저 쓴다. 이어서 재현 명령과 고치기 전후의 출력, 버린 가설과 버린 근거, 회귀 테스트가 있는 곳을 쓴다. 확인하지 못한 것은 원인이 아니라 가설이라고 쓴다. 보여 주는 명령과 출력에서 비밀값은 `<REDACTED>` 로 바꾼다.

고친 뒤 테스트가 결함을 실제로 잡는지 따로 재려면 `pr-workflow` 를, 같은 자리에서 버그가 되풀이되면 `codebase-architecture` 를 연다. 이 스킬들의 이름은 사용자에게 줄 글에 쓰지 않는다.
