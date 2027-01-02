---
name: writing-for-agents
description: Writes and shortens documents that agents read (skills, AGENTS.md, CLAUDE.md, system prompts), and looks back on a finished work session to propose changes to instructions, checks and tools so that the next session wanders less. Use it to write a skill, when an instruction file is too long, when written rules are not followed, when a skill is not picked, or for a retrospective of an agent session. Not for a one-time prompt to a subagent and approval rules (agent-contracts), measuring quality after a prompt change (agent-eval), drawing writing rules from text a person edited (writing), blocking mistakes with lint and CI (pr-workflow), documents for people, or a team retrospective.
---

# 에이전트가 읽는 문서

| 일 | 읽을 파일 |
|---|---|
| 스킬, `AGENTS.md`, `CLAUDE.md`, 프롬프트를 쓰거나 줄이기 | `references/writing.md` |
| 그 문서가 스킬일 때. 안 불리는 스킬의 설명 고치기, 저절로 불리게 할지, 나누기 | 위에 더해 `references/skill-mechanics.md` |
| 끝난 세션을 돌아보고 고칠 것 찾기 | `references/retro.md`. 지침을 고칠 때는 `references/writing.md` 도 |

고칠 레포에 스킬이나 지침을 쓰는 규칙이 이미 있으면 그 규칙이 앞선다.

## 문서를 쓰고 줄일 때

- 지시마다 그것이 없으면 에이전트가 달리 행동하는지를 묻는다. 달라지지 않으면 단어를 다듬지 않고 문장째 지운다. 헷갈리면 있을 때와 없을 때를 돌려 견준다.
- 기계로 잡을 수 있는 규칙은 글로 남기지 않고 린트, 훅, CI 로 옮기자고 한다. 규칙을 적어 놨는데 안 지킨다는 말이 나오면 글을 세게 고치기 전에 이것부터 본다. 글은 그 검사가 켜진 다음에 지운다. 켜지기 전에 지우면 막는 것이 하나도 없다.
- 디렉터리 구조, 스크립트 목록, 명령 사용법처럼 레포를 보면 바로 나오는 것은 지운다. 까닭, 함정, 적혀 있지 않은 약속은 남긴다.
- 하지 말라는 말은 할 일로 바꿔 쓴다. 바꿔 쓸 수 없는 금지만 남기고, 대신 할 일을 옆에 적는다.
- 줄인 결과를 낼 때는 지운 것, 옮긴 것과 옮긴 곳, 남긴 것을 나누어 보여 준다. 뜻이 달라질 수 있는 줄은 지우지 않고 물을 것으로 뺀다. 되돌리기 어려운 일을 막는 규칙(배포, 삭제, 비밀값, 권한)은 짧게 고치더라도 빼지 않는다.

## 세션을 돌아볼 때

- 사용자가 가리킨 세션만 읽는다. 말이 없으면 지금 세션이다. 기록에 나온 비밀값과 개인정보는 결과에 옮기지 않는다.
- 후보마다 세션에서 실제로 있었던 일을 근거로 붙인다. 있었을 법한 문제는 넣지 않는다.
- 고칠 안을 보여 주는 데까지 한다. 지침 파일, 훅, CI 는 사용자가 고른 것만 바꾼다.
