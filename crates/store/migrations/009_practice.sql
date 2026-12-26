-- Migration 9 (MVP v2, session 5): which topic a pack of "Check understanding" was made in, so
-- that deleting the topic can take its questions along (threads.rs, `delete_rows`). Belongs to
-- this device: neither a backup nor the sync carries it. Runs inside the runner's transaction
-- and changes no existing row.
CREATE TABLE practice_pack(
  pack_id TEXT NOT NULL, rev INTEGER NOT NULL, thread_id TEXT NOT NULL,
  PRIMARY KEY(pack_id,rev),
  FOREIGN KEY(pack_id,rev) REFERENCES generated_pack(pack_id,rev) ON DELETE CASCADE) WITHOUT ROWID;
CREATE INDEX practice_pack_thread ON practice_pack(thread_id);
