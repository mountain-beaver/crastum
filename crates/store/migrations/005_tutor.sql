-- Migration 5 (stage 05ui): the tutor's durable settings, the cost meter and generated packs
-- (docs/storage.md). Runs inside the runner's transaction. No credential is ever stored here.

-- Provider profiles, slot bindings, the keyring opt-in flag and instruction overrides, one
-- JSON value per key. Keys are never part of a value.
CREATE TABLE tutor_setting(
  key TEXT PRIMARY KEY NOT NULL,
  value_json TEXT NOT NULL,
  updated_utc INTEGER NOT NULL);

-- One row per model request (a run or one pack draft attempt): the meter line of
-- atlas-tutor plus the reason code. Never any payload or reply text.
CREATE TABLE meter_record(
  seq INTEGER PRIMARY KEY AUTOINCREMENT,
  request_id TEXT NOT NULL,
  skill TEXT NOT NULL,
  provider TEXT NOT NULL,
  model TEXT NOT NULL,
  outcome TEXT NOT NULL,
  code TEXT NOT NULL,
  duration_ms INTEGER NOT NULL CHECK(duration_ms>=0),
  usage_json TEXT NOT NULL,
  cost_json TEXT NOT NULL,
  created_utc INTEGER NOT NULL);
CREATE INDEX meter_recent ON meter_record(created_utc);

-- The host record of a generated pack (atlas-tutor GeneratedRecord as JSON): written in the
-- same transaction as the pack body, and always for exactly that pack's digest.
CREATE TABLE generated_pack(
  pack_id TEXT NOT NULL,
  rev INTEGER NOT NULL,
  digest TEXT NOT NULL,
  record_json TEXT NOT NULL,
  saved_utc INTEGER NOT NULL,
  updated_utc INTEGER NOT NULL,
  PRIMARY KEY(pack_id,rev),
  FOREIGN KEY(pack_id,rev) REFERENCES pack(id,rev));
