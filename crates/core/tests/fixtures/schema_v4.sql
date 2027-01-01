CREATE TABLE topics (
  id INTEGER PRIMARY KEY,
  parent_id INTEGER REFERENCES topics(id),
  name TEXT NOT NULL,
  name_fold TEXT NOT NULL,
  position INTEGER NOT NULL DEFAULT 0,
  trash_id INTEGER
);
CREATE UNIQUE INDEX topics_sibling ON topics (ifnull(parent_id, 0), name_fold) WHERE trash_id IS NULL;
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
  revision INTEGER NOT NULL,
  trash_id INTEGER
);
CREATE UNIQUE INDEX items_key ON items (topic_id, key) WHERE key IS NOT NULL AND trash_id IS NULL;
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
CREATE INDEX review_log_item ON review_log (item_id);
CREATE INDEX items_topic ON items (topic_id);
CREATE INDEX items_trash ON items (trash_id) WHERE trash_id IS NOT NULL;
CREATE INDEX topics_parent ON topics (parent_id);
CREATE TABLE exams (
  id INTEGER PRIMARY KEY,
  started_at INTEGER NOT NULL,
  finished_at INTEGER,
  correct INTEGER,
  requested INTEGER,
  include_learned INTEGER,
  total INTEGER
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
CREATE INDEX exam_questions_item ON exam_questions (item_id);
CREATE TABLE exam_topics (
  exam_id INTEGER NOT NULL REFERENCES exams(id) ON DELETE CASCADE,
  topic_id INTEGER NOT NULL REFERENCES topics(id) ON DELETE CASCADE,
  PRIMARY KEY (exam_id, topic_id)
);
CREATE INDEX exam_topics_topic ON exam_topics (topic_id);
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
CREATE TABLE item_ids (
  id INTEGER PRIMARY KEY CHECK (id = 1),
  last INTEGER NOT NULL
);
CREATE TABLE trash (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  at INTEGER NOT NULL,
  topic_id INTEGER,
  purged INTEGER NOT NULL DEFAULT 0
);
