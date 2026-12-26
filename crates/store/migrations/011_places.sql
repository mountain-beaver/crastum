-- Migration 11 (D-118, D-121): where a topic lives, folders and goals. Adds only: no stored
-- topic, card or answer is rewritten. Runs inside the runner's transaction.

-- The learner's own choice of a place; no subject means none was made. The folder of a topic
-- may name one that is deleted or not here: it is then read as no folder.
ALTER TABLE thread ADD COLUMN place_subject TEXT;
ALTER TABLE thread ADD COLUMN folder_id TEXT;
-- What the naming model said, once per own topic: a subject and a JSON list of the words the
-- topic may be looked for by. A subject here is the mark that the topic was named.
ALTER TABLE thread ADD COLUMN label_subject TEXT;
ALTER TABLE thread ADD COLUMN search_words TEXT;

-- A deleted folder keeps its row without a name: its topics keep the subject they had in it.
CREATE TABLE folder(
  id TEXT PRIMARY KEY NOT NULL, name TEXT NOT NULL, subject TEXT NOT NULL, test_date TEXT,
  created_utc INTEGER NOT NULL, deleted INTEGER NOT NULL DEFAULT 0 CHECK(deleted IN(0,1))) WITHOUT ROWID;

-- Goals. `steps_json`: the steps in order with what the learner marked on them.
CREATE TABLE goal(
  id TEXT PRIMARY KEY NOT NULL, name TEXT NOT NULL, about TEXT NOT NULL, subject TEXT NOT NULL,
  folder_id TEXT, created_utc INTEGER NOT NULL, steps_json TEXT NOT NULL) WITHOUT ROWID;

CREATE TRIGGER sync_folder_insert AFTER INSERT ON folder WHEN (SELECT value FROM sync_meta WHERE key='journal')='1'
  BEGIN INSERT INTO sync_mark(kind,id) SELECT 'folder',NEW.id WHERE NOT EXISTS(SELECT 1 FROM sync_mark WHERE kind='folder' AND id=NEW.id); END;
CREATE TRIGGER sync_folder_update AFTER UPDATE ON folder WHEN (SELECT value FROM sync_meta WHERE key='journal')='1'
  BEGIN INSERT INTO sync_mark(kind,id) SELECT 'folder',NEW.id WHERE NOT EXISTS(SELECT 1 FROM sync_mark WHERE kind='folder' AND id=NEW.id); END;
CREATE TRIGGER sync_folder_delete AFTER DELETE ON folder WHEN (SELECT value FROM sync_meta WHERE key='journal')='1'
  BEGIN INSERT INTO sync_mark(kind,id) SELECT 'folder',OLD.id WHERE NOT EXISTS(SELECT 1 FROM sync_mark WHERE kind='folder' AND id=OLD.id); END;
CREATE TRIGGER sync_goal_insert AFTER INSERT ON goal WHEN (SELECT value FROM sync_meta WHERE key='journal')='1'
  BEGIN INSERT INTO sync_mark(kind,id) SELECT 'goal',NEW.id WHERE NOT EXISTS(SELECT 1 FROM sync_mark WHERE kind='goal' AND id=NEW.id); END;
CREATE TRIGGER sync_goal_update AFTER UPDATE ON goal WHEN (SELECT value FROM sync_meta WHERE key='journal')='1'
  BEGIN INSERT INTO sync_mark(kind,id) SELECT 'goal',NEW.id WHERE NOT EXISTS(SELECT 1 FROM sync_mark WHERE kind='goal' AND id=NEW.id); END;
CREATE TRIGGER sync_goal_delete AFTER DELETE ON goal WHEN (SELECT value FROM sync_meta WHERE key='journal')='1'
  BEGIN INSERT INTO sync_mark(kind,id) SELECT 'goal',OLD.id WHERE NOT EXISTS(SELECT 1 FROM sync_mark WHERE kind='goal' AND id=OLD.id); END;

-- An app before this one kept such changes of other devices in `sync_field` without showing
-- them. The first open after the update writes them into the tables above.
INSERT INTO sync_meta(key,value) VALUES('places_unsettled','1');
