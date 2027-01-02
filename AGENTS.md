# AGENTS.md

이 레포의 구조, 플러그인과 화면을 만드는 법, 권한표, 같이 고칠 곳이다. 지킬 규칙(비밀값, 문구, OS 차이, 릴리스)은 [CLAUDE.md](./CLAUDE.md) 에 있다. 작업 전에 둘 다 읽는다.

## 1. 구조

```
데스크톱(Tauri)   창 · 트레이 · 메뉴 막대 · 플러그인 출처. 앱 서버를 띄우고 지켜본다
  화면(React)     셸(사이드바 · 제목 줄 · 검색) + 화면 + 플러그인 칸(iframe)
      │  call('<이름>', 인자)
앱 서버           화면 RPC(/agent) · AI 도구(/mcp …) · 이벤트
      │
모듈              영역마다 크레이트 하나. 자기 RPC · 도구 · 표를 갖는다
```

| 무엇 | 위치 |
|---|---|
| 데스크톱 | `apps/src/apps/desktop/src-tauri/` |
| 셸 | `apps/src/apps/desktop/src/shell/` |
| 화면 | `apps/src/apps/desktop/src/screens/<id>/` |
| 화면들이 같이 쓰는 것 | `apps/src/apps/desktop/src/parts/`, 기본 컴포넌트와 색 토큰은 `apps/src/modules/ui/` |
| 앱 서버 | `apps/src/apps/app-server/` |
| 명령줄 | `apps/src/apps/cli/` |
| 모듈 | `apps/src/modules/<이름>/`. 하는 일은 각 `src/lib.rs` 의 첫 줄에 있다 |
| 내장 플러그인 | `apps/src/plugins/window/` (오늘 · 할 일 보기 · 노트 · 사람 · 그래프 · 자동화) |
| 문구 · 도움말 · AI 지침 | `apps/locales/<언어>/`, `apps/docs/`, `apps/skills/` |
| DB | `apps/db/sqlite/` (번호 규칙은 그 폴더의 README) |

경계

- 화면은 앱 서버의 RPC 로만 자료를 읽고 쓴다.
- 표의 SQL 은 그 표의 주인 모듈만 쓴다.
- 외부 서비스에 쓰는 일은 `outputs` 모듈만 한다. Run 의 GitHub 브랜치와 PR 만 `runs` 가 한다.
- 비밀값은 `secrets` 모듈만 다룬다.
- 데이터는 `~/.tting/` 에 있다. 시험과 개발에서는 `TTING_HOME` 을 임시 폴더로 준다. 주지 않고 서버를 켜면 쓰던 DB 가 새 구조로 바뀐다.

## 2. 플러그인을 만드는 법

새 기능 묶음은 플러그인으로 만든다. 코드는 `VMS-Holdings/tting-task-manager-plugin` 에 두고, 만드는 순서와 검사는 그 레포의 `HARNESS.md`, manifest 와 문구와 플러그인끼리 부르는 규칙은 `CONTRIBUTING.md` 를 따른다. tting-os 와 같은 저장소를 쓴다. 아래는 이 앱이 읽는 것이다.

| `plugin.json` | 뜻 |
|---|---|
| `id`, `version` | `id` 는 소문자 · 숫자 · `_`. 화면 파일은 버전으로 캐시되므로 고치면 `version` 을 올린다 |
| `name`, `description` | `$t:키` 면 플러그인의 `locales/<언어>.json` 에서 읽는다 |
| `category` | 목록의 카테고리. `modules/plugins/src/manifest.rs` 의 `CATEGORIES` 에 있는 이름만 쓴다. 없으면 「기타」로 간다 |
| `apps`, `minAppVersion` | 되는 앱과 그 최소 버전. `apps` 에 `tting-task-manager` 가 없으면 여기서는 설치되지 않는다. `apps` 가 없으면 `minAppVersion` 으로 판단한다 |
| `ui`, `menu` | 플러그인 화면. `menu.header` 가 `own` 이면 제목 줄도 플러그인이 그린다 |
| `contributes.views` | 앱 화면의 보기 자리에 넣는 보기. `replaces` 를 적으면 사람이 골라 원래 보기와 바꾼다 |
| `server`, `mcp` | 플러그인 프로세스와 그 도구. 도구는 `/mcp/plugins/<id>` 로 나간다 |
| `settings` | 플러그인 상세의 설정 탭에 그린다 |
| `provides`, `requires` | 다른 플러그인에 여는 호출, 부르는 호출 |
| `permissions` | 네트워크 · 파일 · 프로그램 · 앱 RPC. 아래 3절 |
| `app` | 아이콘 바탕색(`tile`)만 읽는다. 창과 위젯은 tting-os 의 것이다 |

- 만드는 중인 플러그인은 `<TTING_HOME>/plugins/dev.json` 에 `{"dirs": ["/절대/경로"]}` 로 붙인다.
- AI 비서는 플러그인 화면을 읽고 누른다. 누를 것마다 이름(글 · `aria-label` · `<label>`)을 두고, 고른 것은 `aria-selected` 같은 상태로 나타내고, 읽히면 안 되는 자리에는 `data-tting-private` 를 붙인다.
- 서버 프로세스가 있으면 `activate` 답의 `asks` 에 사람의 승인을 받을 메서드를 적는다.

## 3. 플러그인 권한표

`permissions.app` 에 적은 것만 열린다. 정본은 `apps/src/modules/plugins/src/access.rs` 다.

| 범위 (`SCOPES`) | 열리는 것 |
|---|---|
| `tasks:read`, `tasks:write` | 할 일 · 프로젝트 · 폴더 읽기, 만들기와 고치기 |
| `today:read` | 내 차례 · 일정 · 시작 안내 |
| `runs:read` | Run 목록과 지금 도는 Run |
| `chat:read`, `chat:write` | 대화방과 메시지 읽기, 방 만들기 · 멈추기 · 모델 바꾸기 · 끝내기 |
| `notes:read`, `notes:write` | 노트 읽기, 만들기 · 고치기 · 휴지통으로 옮기기 |
| `memory:read`, `memory:write` | 지식 찾기, 지식 확인 · 정리. 처음 쓸 때 사람에게 묻는다 |
| `people:read`, `people:write` | 사람과 연결 |
| `models:read` | 모델과 역할 |
| `automations:read`, `automations:write` | 스케줄 · 감시 · 반복 작업 |
| `process:read` | 이 컴퓨터의 프로세스 |

- 사람이 눌러야 하는 동작(`ACTIONS`: `app.finish` · `app.delete` · `chat.send` · `runs.start` · `outputs.release` 등)은 이름을 하나씩 적고, 화면에서 시작된 요청만 통과한다.
- `process.end` 와 `process.slow` 는 도구의 승인 카드에서 허용했을 때도 한 번 된다.
- 설정 · 비밀값 · 계정 · 플러그인 관리는 열지 않는다.
- 파일은 `permissions.filesystem` 의 `data`(플러그인의 폴더) · `vault:read` · `vault:write` 셋뿐이다.

## 4. 같이 고칠 곳

| 더하는 것 | 같이 고칠 곳 |
|---|---|
| 화면 RPC | 그 모듈의 `rpc()` → `desktop/src/api.ts` 의 `Methods` 와 `api-types.ts` → `desktop/src/fixtures/` 의 고정 자료 → `app-server/src/tools_tests.rs` 의 `COVERED`(같은 일을 하는 AI 도구) 또는 `LEFT_OUT`(까닭) |
| 새 모듈 | `apps/Cargo.toml`, `app-server/Cargo.toml`, `app-server/src/main.rs` 의 `build_rpc` |
| 화면 | `desktop/src/shell/apps.ts` 의 `APPS` 한 줄(이름 · 아이콘 · 색 · 자리 · 끌 수 있는지)과 `desktop/src/screens/registry.ts` 한 줄. 사이드바 · ⌘K · 설정 · 오류 도움이 `APPS` 를 읽는다 |
| 설정 키 | `config/src/types.rs` · `apps/config.example.yml` → `settings/src/lib.rs` 의 `EDITABLE` 과 `settings.get` → `api-types.ts` · `fixtures/system.ts` → 설정 화면과 `screens/settings/menus.ts` 의 검색 키 |
| 문구 | `apps/locales/` 의 7개 언어. en · ko 밖의 언어는 `_review.json` 에 키를 더한다 |
| AI 도구 | `apps/skills/app-sessions/<스킬>/SKILL.md` 의 설명. 서버 하나에 도구는 100개까지다 |
| 플러그인 권한 | `access.rs` 의 `SCOPES` → `desktop/src/screens/plugins/model.ts` 의 `SCOPE_METHODS` → 7개 언어의 `plugins.scope.<범위>`(`:` 와 `.` 는 `_` 로) → 위 권한표 |
| 플러그인 카테고리 | `manifest.rs` 의 `CATEGORIES` → `model.ts` 의 `CATEGORIES` → 7개 언어의 `plugins.category.<이름>` |
| DB 표 | `apps/db/sqlite/` 에 다음 번호 파일. 이미 낸 파일은 고치지 않는다 |
| 사람이 보는 동작 | `apps/docs/` 의 도움말(en · ko · ja) |
