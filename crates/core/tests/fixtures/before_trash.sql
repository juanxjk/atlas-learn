CREATE TABLE topics (
  id INTEGER PRIMARY KEY,
  parent_id INTEGER REFERENCES topics(id),
  name TEXT NOT NULL,
  name_fold TEXT NOT NULL,
  position INTEGER NOT NULL DEFAULT 0
);
CREATE UNIQUE INDEX topics_sibling ON topics (ifnull(parent_id, 0), name_fold);
CREATE TABLE import_batches (
  id INTEGER PRIMARY KEY,
  source TEXT NOT NULL,
  format_version INTEGER NOT NULL,
  created_at INTEGER NOT NULL
);
CREATE TABLE items (
  id INTEGER PRIMARY KEY,
  topic_id INTEGER NOT NULL REFERENCES topics(id),
  kind TEXT NOT NULL,
  key TEXT,
  content TEXT NOT NULL,
  revision INTEGER NOT NULL
);
CREATE UNIQUE INDEX items_key ON items (topic_id, key) WHERE key IS NOT NULL;
CREATE TABLE item_revisions (
  item_id INTEGER NOT NULL REFERENCES items(id),
  revision INTEGER NOT NULL,
  content TEXT NOT NULL,
  batch_id INTEGER NOT NULL REFERENCES import_batches(id),
  PRIMARY KEY (item_id, revision)
);
CREATE TABLE schedule (
  item_id INTEGER PRIMARY KEY REFERENCES items(id),
  stability REAL NOT NULL,
  difficulty REAL NOT NULL,
  stability_fast REAL NOT NULL,
  last_review INTEGER NOT NULL,
  due INTEGER NOT NULL,
  introduced_at INTEGER
);
CREATE TABLE review_log (
  id INTEGER PRIMARY KEY,
  item_id INTEGER NOT NULL REFERENCES items(id),
  revision INTEGER NOT NULL,
  at INTEGER NOT NULL,
  rating INTEGER NOT NULL,
  response_ms INTEGER,
  chosen_option INTEGER,
  source TEXT NOT NULL
);
CREATE TABLE exams (
  id INTEGER PRIMARY KEY,
  started_at INTEGER NOT NULL,
  finished_at INTEGER,
  correct INTEGER
);
CREATE TABLE exam_questions (
  exam_id INTEGER NOT NULL REFERENCES exams(id),
  position INTEGER NOT NULL,
  item_id INTEGER NOT NULL REFERENCES items(id),
  revision INTEGER NOT NULL,
  option_order TEXT NOT NULL,
  chosen INTEGER,
  PRIMARY KEY (exam_id, position)
);
CREATE TABLE learned (
  item_id INTEGER PRIMARY KEY REFERENCES items(id) ON DELETE CASCADE,
  at INTEGER NOT NULL
);
CREATE TABLE highlight_notes (
  item_id INTEGER NOT NULL REFERENCES items(id) ON DELETE CASCADE,
  hid TEXT NOT NULL CHECK (length(hid) BETWEEN 4 AND 16),
  note TEXT NOT NULL DEFAULT '',
  status TEXT NOT NULL DEFAULT '' CHECK (status IN ('', 'study', 'known')),
  card_key TEXT NOT NULL DEFAULT '',
  PRIMARY KEY (item_id, hid)
);
CREATE TABLE video_transcripts (
  item_id INTEGER NOT NULL REFERENCES items(id) ON DELETE CASCADE,
  video_id TEXT NOT NULL CHECK (length(video_id) = 11),
  title TEXT NOT NULL DEFAULT '',
  lang TEXT NOT NULL DEFAULT '',
  source TEXT NOT NULL CHECK (source IN ('fetched', 'pasted')),
  transcript TEXT NOT NULL DEFAULT '[]',
  PRIMARY KEY (item_id, video_id)
);
