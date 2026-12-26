-- Migration 3: what the desktop app needs beyond the reference model (docs/storage.md).
-- Runs inside the runner's transaction. Rebuilt tables copy every existing row.

-- Threads: a lesson thread names its built-in topic; an own topic (D-68) has none.
ALTER TABLE thread ADD COLUMN kind TEXT NOT NULL DEFAULT 'lesson' CHECK(kind IN('lesson','own'));
ALTER TABLE thread ADD COLUMN topic TEXT;
ALTER TABLE thread ADD COLUMN created_utc INTEGER NOT NULL DEFAULT 0;

-- Thread state: a conversation-only thread has drafts and a private note but no session,
-- so session_id becomes optional. The composite key still ties a session to its own thread.
CREATE TABLE thread_state_v3(
  thread_id TEXT PRIMARY KEY NOT NULL REFERENCES thread(id),
  session_id TEXT,
  note TEXT NOT NULL,
  draft TEXT NOT NULL,
  scene_json TEXT NOT NULL,
  view_json TEXT NOT NULL,
  seq INTEGER NOT NULL CHECK(seq>=0),
  updated_utc INTEGER NOT NULL DEFAULT 0,
  FOREIGN KEY(thread_id,session_id) REFERENCES session(thread_id,id));
INSERT INTO thread_state_v3(thread_id,session_id,note,draft,scene_json,view_json,seq)
  SELECT thread_id,session_id,note,draft,scene_json,view_json,seq FROM thread_state;
DROP TABLE thread_state;
ALTER TABLE thread_state_v3 RENAME TO thread_state;

-- Assessment runs (quick checks, placement, exams, reviews, delayed transfer) are not tied
-- to one task session: they hold their items in the snapshot. Pack and thread are optional.
CREATE TABLE assessment_run_v3(
  id TEXT PRIMARY KEY NOT NULL,
  session_id TEXT REFERENCES session(id),
  thread_id TEXT REFERENCES thread(id),
  pack_id TEXT,
  rev INTEGER,
  cursor INTEGER NOT NULL CHECK(cursor>=0),
  state_json TEXT NOT NULL,
  updated_utc INTEGER NOT NULL DEFAULT 0,
  finished_utc INTEGER,
  FOREIGN KEY(pack_id,rev) REFERENCES pack(id,rev));
INSERT INTO assessment_run_v3(id,session_id,cursor,state_json,finished_utc)
  SELECT id,session_id,cursor,state_json,finished_utc FROM assessment_run;
DROP TABLE assessment_run;
ALTER TABLE assessment_run_v3 RENAME TO assessment_run;
CREATE INDEX run_open ON assessment_run(finished_utc,updated_utc);

-- Messages get a creation time; sessions remember when they started.
ALTER TABLE message ADD COLUMN created_utc INTEGER NOT NULL DEFAULT 0;
ALTER TABLE session ADD COLUMN started_utc INTEGER NOT NULL DEFAULT 0;

-- Library notes: private, per topic or per thread.
CREATE TABLE note(
  id TEXT PRIMARY KEY NOT NULL,
  topic TEXT,
  thread_id TEXT REFERENCES thread(id),
  body TEXT NOT NULL,
  updated_utc INTEGER NOT NULL);

-- Store bookkeeping: change counter (restore previews are checked against it) and the
-- time of the last committed write.
CREATE TABLE store_meta(key TEXT PRIMARY KEY NOT NULL, value INTEGER NOT NULL);
INSERT INTO store_meta(key,value) VALUES('data_rev',0),('last_saved_utc',0);
