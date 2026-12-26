-- Migration 12 (D-132, D-135): tasks the learner took out of the review, and what a topic
-- keeps on this device beside the conversation. Adds only: no stored pack, card or answer is
-- rewritten. Runs inside the runner's transaction.

-- `skill` is the key of `review`. A task put back keeps its row: the mark is a register of the
-- sync. The pack may not be here (yet), so nothing refers to it.
CREATE TABLE task_mark(
  skill TEXT PRIMARY KEY NOT NULL, withdrawn INTEGER NOT NULL CHECK(withdrawn IN(0,1)),
  reason TEXT NOT NULL DEFAULT '', updated_utc INTEGER NOT NULL) WITHOUT ROWID;

-- An open check, a typed answer, the points of the last check. Never synced or exported.
CREATE TABLE thread_aside(
  thread_id TEXT NOT NULL REFERENCES thread(id) ON DELETE CASCADE,
  key TEXT NOT NULL CHECK(key IN('check','answer','points')),
  value_json TEXT NOT NULL, updated_utc INTEGER NOT NULL,
  PRIMARY KEY(thread_id,key)) WITHOUT ROWID;

CREATE TRIGGER sync_task_insert AFTER INSERT ON task_mark WHEN (SELECT value FROM sync_meta WHERE key='journal')='1'
  BEGIN INSERT INTO sync_mark(kind,id) SELECT 'task',NEW.skill WHERE NOT EXISTS(SELECT 1 FROM sync_mark WHERE kind='task' AND id=NEW.skill); END;
CREATE TRIGGER sync_task_update AFTER UPDATE ON task_mark WHEN (SELECT value FROM sync_meta WHERE key='journal')='1'
  BEGIN INSERT INTO sync_mark(kind,id) SELECT 'task',NEW.skill WHERE NOT EXISTS(SELECT 1 FROM sync_mark WHERE kind='task' AND id=NEW.skill); END;
CREATE TRIGGER sync_task_delete AFTER DELETE ON task_mark WHEN (SELECT value FROM sync_meta WHERE key='journal')='1'
  BEGIN INSERT INTO sync_mark(kind,id) SELECT 'task',OLD.skill WHERE NOT EXISTS(SELECT 1 FROM sync_mark WHERE kind='task' AND id=OLD.skill); END;

-- As `places_unsettled` of migration 11: an earlier app kept the marks of other devices in
-- `sync_field`; the first open after the update writes them into the table.
INSERT INTO sync_meta(key,value) VALUES('marks_unsettled','1');
