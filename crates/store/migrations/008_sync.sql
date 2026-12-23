-- Migration 8 (MVP v2, session 5.5b, docs/sync.md): the journal of the sync through the
-- learner's own bucket. Runs inside the runner's transaction and changes no existing row.
-- Everything here belongs to this device: no backup carries it. Never a credential.

-- Device id, clock, journal switch, bucket address and vault id, one text per key.
CREATE TABLE sync_meta(key TEXT PRIMARY KEY NOT NULL, value TEXT NOT NULL);
INSERT INTO sync_meta(key,value) VALUES('journal','0');

-- Rows changed by the current transaction; emptied before every commit.
CREATE TABLE sync_mark(kind TEXT NOT NULL, id TEXT NOT NULL, PRIMARY KEY(kind,id)) WITHOUT ROWID;

-- Last-writer registers: the winning value of one field with its clock.
CREATE TABLE sync_field(
  kind TEXT NOT NULL, id TEXT NOT NULL, field TEXT NOT NULL,
  hlc TEXT NOT NULL, value_json TEXT NOT NULL,
  PRIMARY KEY(kind,id,field)) WITHOUT ROWID;

-- Messages: the clock of the creation (their order) and of the last write.
CREATE TABLE sync_message(id TEXT PRIMARY KEY NOT NULL, order_hlc TEXT NOT NULL, hlc TEXT NOT NULL) WITHOUT ROWID;

-- Note texts no other version replaces (body NULL: deleted), and per device the newest
-- version seen: a version seen and not held here was replaced.
CREATE TABLE sync_note_version(
  note_id TEXT NOT NULL, hlc TEXT NOT NULL, body TEXT, updated_utc INTEGER NOT NULL,
  PRIMARY KEY(note_id,hlc)) WITHOUT ROWID;
CREATE TABLE sync_note_seen(note_id TEXT NOT NULL, device TEXT NOT NULL, hlc TEXT NOT NULL, PRIMARY KEY(note_id,device)) WITHOUT ROWID;

-- Finished sessions by content key; the session id is a local name.
CREATE TABLE sync_session(key TEXT PRIMARY KEY NOT NULL, session_id TEXT NOT NULL, hlc TEXT NOT NULL) WITHOUT ROWID;

-- What review memory is recomputed from. Survives the deletion of a topic.
CREATE TABLE review_log(
  attempt_id TEXT PRIMARY KEY NOT NULL, skill TEXT NOT NULL, at_utc INTEGER NOT NULL,
  grade TEXT NOT NULL, eliminated INTEGER NOT NULL CHECK(eliminated IN(0,1)), kept_json TEXT NOT NULL) WITHOUT ROWID;
CREATE INDEX review_log_skill ON review_log(skill,at_utc,attempt_id);
CREATE TABLE review_baseline(
  skill TEXT PRIMARY KEY NOT NULL, at_utc INTEGER NOT NULL, attempt_id TEXT NOT NULL,
  memory_json TEXT NOT NULL, kept_json TEXT NOT NULL) WITHOUT ROWID;

-- Events of deleted topics, so a topic can return whole.
CREATE TABLE sync_trash(
  thread_id TEXT NOT NULL, kind TEXT NOT NULL, id TEXT NOT NULL, event_json TEXT NOT NULL,
  PRIMARY KEY(kind,id)) WITHOUT ROWID;
CREATE INDEX sync_trash_thread ON sync_trash(thread_id);

-- Received events that wait for a pack, a topic or an attempt.
CREATE TABLE sync_pending(digest TEXT PRIMARY KEY NOT NULL, device TEXT NOT NULL, reason TEXT NOT NULL, event_json TEXT NOT NULL) WITHOUT ROWID;

-- Changes to send. The event is built from the current rows when a batch is sealed.
CREATE TABLE sync_outbox(
  ord INTEGER PRIMARY KEY AUTOINCREMENT, kind TEXT NOT NULL, id TEXT NOT NULL, field TEXT NOT NULL,
  marked_utc INTEGER NOT NULL, UNIQUE(kind,id,field));
-- Encrypted batches whose upload is not confirmed: a retry sends the same bytes.
CREATE TABLE sync_sealed(seq INTEGER PRIMARY KEY NOT NULL, object_key TEXT NOT NULL UNIQUE, bytes BLOB NOT NULL);

-- How far each other device has been read.
CREATE TABLE sync_peer(device TEXT PRIMARY KEY NOT NULL, seq INTEGER NOT NULL CHECK(seq>=0), last_key TEXT NOT NULL, code TEXT) WITHOUT ROWID;

-- Marks: no write to these tables can miss the journal. Not INSERT OR IGNORE: the conflict
-- rule of the outer statement (an upsert) replaces the one written inside a trigger.
CREATE TRIGGER sync_thread_insert AFTER INSERT ON thread WHEN (SELECT value FROM sync_meta WHERE key='journal')='1'
  BEGIN INSERT INTO sync_mark(kind,id) SELECT 'thread',NEW.id WHERE NOT EXISTS(SELECT 1 FROM sync_mark WHERE kind='thread' AND id=NEW.id); END;
CREATE TRIGGER sync_thread_update AFTER UPDATE ON thread WHEN (SELECT value FROM sync_meta WHERE key='journal')='1'
  BEGIN INSERT INTO sync_mark(kind,id) SELECT 'thread',NEW.id WHERE NOT EXISTS(SELECT 1 FROM sync_mark WHERE kind='thread' AND id=NEW.id); END;
CREATE TRIGGER sync_thread_delete AFTER DELETE ON thread WHEN (SELECT value FROM sync_meta WHERE key='journal')='1'
  BEGIN INSERT INTO sync_mark(kind,id) SELECT 'thread',OLD.id WHERE NOT EXISTS(SELECT 1 FROM sync_mark WHERE kind='thread' AND id=OLD.id); END;
CREATE TRIGGER sync_message_insert AFTER INSERT ON message WHEN (SELECT value FROM sync_meta WHERE key='journal')='1'
  BEGIN INSERT INTO sync_mark(kind,id) SELECT 'message',NEW.id WHERE NOT EXISTS(SELECT 1 FROM sync_mark WHERE kind='message' AND id=NEW.id); END;
CREATE TRIGGER sync_message_update AFTER UPDATE ON message WHEN (SELECT value FROM sync_meta WHERE key='journal')='1'
  BEGIN INSERT INTO sync_mark(kind,id) SELECT 'message',NEW.id WHERE NOT EXISTS(SELECT 1 FROM sync_mark WHERE kind='message' AND id=NEW.id); END;
CREATE TRIGGER sync_message_delete AFTER DELETE ON message WHEN (SELECT value FROM sync_meta WHERE key='journal')='1'
  BEGIN INSERT INTO sync_mark(kind,id) SELECT 'message',OLD.id WHERE NOT EXISTS(SELECT 1 FROM sync_mark WHERE kind='message' AND id=OLD.id); END;
CREATE TRIGGER sync_note_insert AFTER INSERT ON note WHEN (SELECT value FROM sync_meta WHERE key='journal')='1'
  BEGIN INSERT INTO sync_mark(kind,id) SELECT 'note',NEW.id WHERE NOT EXISTS(SELECT 1 FROM sync_mark WHERE kind='note' AND id=NEW.id); END;
CREATE TRIGGER sync_note_update AFTER UPDATE ON note WHEN (SELECT value FROM sync_meta WHERE key='journal')='1'
  BEGIN INSERT INTO sync_mark(kind,id) SELECT 'note',NEW.id WHERE NOT EXISTS(SELECT 1 FROM sync_mark WHERE kind='note' AND id=NEW.id); END;
CREATE TRIGGER sync_note_delete AFTER DELETE ON note WHEN (SELECT value FROM sync_meta WHERE key='journal')='1'
  BEGIN INSERT INTO sync_mark(kind,id) SELECT 'note',OLD.id WHERE NOT EXISTS(SELECT 1 FROM sync_mark WHERE kind='note' AND id=OLD.id); END;
CREATE TRIGGER sync_setting_insert AFTER INSERT ON setting WHEN (SELECT value FROM sync_meta WHERE key='journal')='1'
  BEGIN INSERT INTO sync_mark(kind,id) SELECT 'setting',NEW.name WHERE NOT EXISTS(SELECT 1 FROM sync_mark WHERE kind='setting' AND id=NEW.name); END;
CREATE TRIGGER sync_setting_update AFTER UPDATE ON setting WHEN (SELECT value FROM sync_meta WHERE key='journal')='1'
  BEGIN INSERT INTO sync_mark(kind,id) SELECT 'setting',NEW.name WHERE NOT EXISTS(SELECT 1 FROM sync_mark WHERE kind='setting' AND id=NEW.name); END;
CREATE TRIGGER sync_setting_delete AFTER DELETE ON setting WHEN (SELECT value FROM sync_meta WHERE key='journal')='1'
  BEGIN INSERT INTO sync_mark(kind,id) SELECT 'setting',OLD.name WHERE NOT EXISTS(SELECT 1 FROM sync_mark WHERE kind='setting' AND id=OLD.name); END;
CREATE TRIGGER sync_skill_preference_insert AFTER INSERT ON skill_preference WHEN (SELECT value FROM sync_meta WHERE key='journal')='1'
  BEGIN INSERT INTO sync_mark(kind,id) SELECT 'setting','skills_off' WHERE NOT EXISTS(SELECT 1 FROM sync_mark WHERE kind='setting' AND id='skills_off'); END;
CREATE TRIGGER sync_skill_preference_update AFTER UPDATE ON skill_preference WHEN (SELECT value FROM sync_meta WHERE key='journal')='1'
  BEGIN INSERT INTO sync_mark(kind,id) SELECT 'setting','skills_off' WHERE NOT EXISTS(SELECT 1 FROM sync_mark WHERE kind='setting' AND id='skills_off'); END;
CREATE TRIGGER sync_skill_preference_delete AFTER DELETE ON skill_preference WHEN (SELECT value FROM sync_meta WHERE key='journal')='1'
  BEGIN INSERT INTO sync_mark(kind,id) SELECT 'setting','skills_off' WHERE NOT EXISTS(SELECT 1 FROM sync_mark WHERE kind='setting' AND id='skills_off'); END;
CREATE TRIGGER sync_session_insert AFTER INSERT ON session WHEN (SELECT value FROM sync_meta WHERE key='journal')='1'
  BEGIN INSERT INTO sync_mark(kind,id) SELECT 'session',NEW.id WHERE NOT EXISTS(SELECT 1 FROM sync_mark WHERE kind='session' AND id=NEW.id); END;
CREATE TRIGGER sync_session_update AFTER UPDATE ON session WHEN (SELECT value FROM sync_meta WHERE key='journal')='1'
  BEGIN INSERT INTO sync_mark(kind,id) SELECT 'session',NEW.id WHERE NOT EXISTS(SELECT 1 FROM sync_mark WHERE kind='session' AND id=NEW.id); END;
CREATE TRIGGER sync_session_delete AFTER DELETE ON session WHEN (SELECT value FROM sync_meta WHERE key='journal')='1'
  BEGIN INSERT INTO sync_mark(kind,id) SELECT 'session',OLD.id WHERE NOT EXISTS(SELECT 1 FROM sync_mark WHERE kind='session' AND id=OLD.id); END;
CREATE TRIGGER sync_review_answer_insert AFTER INSERT ON review_answer WHEN (SELECT value FROM sync_meta WHERE key='journal')='1'
  BEGIN INSERT INTO sync_mark(kind,id) SELECT 'review_answer',NEW.client_event WHERE NOT EXISTS(SELECT 1 FROM sync_mark WHERE kind='review_answer' AND id=NEW.client_event); END;
CREATE TRIGGER sync_review_answer_update AFTER UPDATE ON review_answer WHEN (SELECT value FROM sync_meta WHERE key='journal')='1'
  BEGIN INSERT INTO sync_mark(kind,id) SELECT 'review_answer',NEW.client_event WHERE NOT EXISTS(SELECT 1 FROM sync_mark WHERE kind='review_answer' AND id=NEW.client_event); END;
CREATE TRIGGER sync_review_answer_delete AFTER DELETE ON review_answer WHEN (SELECT value FROM sync_meta WHERE key='journal')='1'
  BEGIN INSERT INTO sync_mark(kind,id) SELECT 'review_answer',OLD.client_event WHERE NOT EXISTS(SELECT 1 FROM sync_mark WHERE kind='review_answer' AND id=OLD.client_event); END;
CREATE TRIGGER sync_generated_pack_insert AFTER INSERT ON generated_pack WHEN (SELECT value FROM sync_meta WHERE key='journal')='1'
  BEGIN INSERT INTO sync_mark(kind,id) SELECT 'pack',NEW.pack_id||'@'||NEW.rev WHERE NOT EXISTS(SELECT 1 FROM sync_mark WHERE kind='pack' AND id=NEW.pack_id||'@'||NEW.rev); END;
CREATE TRIGGER sync_generated_pack_update AFTER UPDATE ON generated_pack WHEN (SELECT value FROM sync_meta WHERE key='journal')='1'
  BEGIN INSERT INTO sync_mark(kind,id) SELECT 'pack',NEW.pack_id||'@'||NEW.rev WHERE NOT EXISTS(SELECT 1 FROM sync_mark WHERE kind='pack' AND id=NEW.pack_id||'@'||NEW.rev); END;
CREATE TRIGGER sync_generated_pack_delete AFTER DELETE ON generated_pack WHEN (SELECT value FROM sync_meta WHERE key='journal')='1'
  BEGIN INSERT INTO sync_mark(kind,id) SELECT 'pack',OLD.pack_id||'@'||OLD.rev WHERE NOT EXISTS(SELECT 1 FROM sync_mark WHERE kind='pack' AND id=OLD.pack_id||'@'||OLD.rev); END;
CREATE TRIGGER sync_thread_state_insert AFTER INSERT ON thread_state WHEN (SELECT value FROM sync_meta WHERE key='journal')='1'
  BEGIN INSERT INTO sync_mark(kind,id) SELECT 'thread',NEW.thread_id WHERE NOT EXISTS(SELECT 1 FROM sync_mark WHERE kind='thread' AND id=NEW.thread_id); END;
CREATE TRIGGER sync_thread_state_update AFTER UPDATE ON thread_state WHEN (SELECT value FROM sync_meta WHERE key='journal')='1'
  BEGIN INSERT INTO sync_mark(kind,id) SELECT 'thread',NEW.thread_id WHERE NOT EXISTS(SELECT 1 FROM sync_mark WHERE kind='thread' AND id=NEW.thread_id); END;
CREATE TRIGGER sync_thread_state_delete AFTER DELETE ON thread_state WHEN (SELECT value FROM sync_meta WHERE key='journal')='1'
  BEGIN INSERT INTO sync_mark(kind,id) SELECT 'thread',OLD.thread_id WHERE NOT EXISTS(SELECT 1 FROM sync_mark WHERE kind='thread' AND id=OLD.thread_id); END;
