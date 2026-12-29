-- 메일이 있는 곳에 스팸함과 사용자가 만든 폴더를 더하고, 라벨과 다시 알림을 적는다. CHECK 는 고칠 수 없어 새 표로 옮긴다.
CREATE TABLE mail_state_next (
  item_id        TEXT PRIMARY KEY REFERENCES items (id),
  -- uids 를 매긴 계정. 같은 메일을 다른 계정도 받으면 items.account 와 달라지고, 그 번호는 쓰지 않는다.
  account        TEXT,
  uid_validity   INTEGER,
  -- 지금 있는 폴더의 메일 번호(JSON). 같은 메일이 두 통 들어 있으면 둘이다.
  uids           TEXT NOT NULL DEFAULT '[]',
  seen           INTEGER NOT NULL DEFAULT 0,
  flagged        INTEGER NOT NULL DEFAULT 0,
  -- 수집할 때 받은 값(IMAP 이 아닌 연결). 이 값이 바뀌었을 때만 따라가야 앱에서 바꾼 표시가 남는다.
  server_seen    INTEGER,
  server_flagged INTEGER,
  -- folder: 사용자가 만든 폴더. gone: 받은편지함에서 사라졌고 아직 찾지 못했다.
  place          TEXT NOT NULL DEFAULT 'inbox'
                 CHECK (place IN ('inbox', 'archive', 'folder', 'spam', 'trash', 'gone')),
  -- place 가 folder 일 때 그 폴더의 이름
  folder         TEXT,
  -- 사용자가 만든 라벨(JSON). Gmail 만.
  labels         TEXT NOT NULL DEFAULT '[]',
  snoozed_until  INTEGER,
  -- 다시 알린 때. 받은편지함에서 이 시각의 자리에 놓는다.
  returned_at    INTEGER,
  -- gone 인 메일을 다른 폴더에서 찾아본 때
  sought_at      INTEGER,
  updated_at     INTEGER NOT NULL
) WITHOUT ROWID, STRICT;
INSERT INTO mail_state_next (item_id, account, uid_validity, uids, seen, flagged, server_seen, server_flagged, place, updated_at)
  SELECT item_id, account, uid_validity, uids, seen, flagged, server_seen, server_flagged, place, updated_at FROM mail_state;
DROP TABLE mail_state;
ALTER TABLE mail_state_next RENAME TO mail_state;
CREATE INDEX mail_state_snoozed ON mail_state (snoozed_until) WHERE snoozed_until IS NOT NULL;

-- 계정마다 사용자가 만든 폴더. 수집할 때마다 새로 적는다.
CREATE TABLE mail_folders (
  account    TEXT PRIMARY KEY,
  -- 폴더가 라벨이다(Gmail).
  labels     INTEGER NOT NULL DEFAULT 0,
  -- [{name, title, depth}]
  items      TEXT NOT NULL DEFAULT '[]',
  updated_at INTEGER NOT NULL
) WITHOUT ROWID, STRICT;
