-- Migration 6 (stage MVP, D-98): the working state of screens that keep it themselves, as
-- named JSON texts (the Studio's thread, notes and preferences, its practice sessions of the
-- draft lesson). Runs inside the runner's transaction. Never a credential.
CREATE TABLE ui_state(
  key TEXT PRIMARY KEY NOT NULL,
  value TEXT NOT NULL,
  updated_utc INTEGER NOT NULL);
