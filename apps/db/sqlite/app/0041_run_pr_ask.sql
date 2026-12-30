-- runs.pr_ask: 열 수 있는 GitHub 계정이 없어 사용자가 열어 줄 PR `{repo, branch, base, title, body, at}`.
-- PR 이 붙으면(사용자가 주소를 붙이거나 앱이 GitHub 에서 찾으면) 비운다.
ALTER TABLE runs ADD COLUMN pr_ask TEXT;
