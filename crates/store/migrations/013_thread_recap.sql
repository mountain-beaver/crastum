-- Migration 13 (D-132 d): a topic also keeps, on this device only, the summary of its older
-- turns. SQLite cannot change a CHECK, so the table is made anew with every row it had.
-- Runs inside the runner's transaction.
CREATE TABLE thread_aside_new(
  thread_id TEXT NOT NULL REFERENCES thread(id) ON DELETE CASCADE,
  key TEXT NOT NULL CHECK(key IN('check','answer','points','recap')),
  value_json TEXT NOT NULL, updated_utc INTEGER NOT NULL,
  PRIMARY KEY(thread_id,key)) WITHOUT ROWID;
INSERT INTO thread_aside_new(thread_id, key, value_json, updated_utc)
  SELECT thread_id, key, value_json, updated_utc FROM thread_aside;
DROP TABLE thread_aside;
ALTER TABLE thread_aside_new RENAME TO thread_aside;
