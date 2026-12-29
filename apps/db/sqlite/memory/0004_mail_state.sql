-- 메일의 읽음 · 별표 · 있는 곳. 자주 바뀌고 찾는 글이 아니라서 items 밖에 둔다(items 를 고치면 다시 색인한다).
CREATE TABLE mail_state (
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
  -- gone: 다른 메일 앱에서 받은편지함 밖으로 옮겼다. 어디로 갔는지는 모른다.
  place          TEXT NOT NULL DEFAULT 'inbox' CHECK (place IN ('inbox', 'archive', 'trash', 'gone')),
  updated_at     INTEGER NOT NULL
) WITHOUT ROWID, STRICT;
