-- Migration 4 (stage 04, docs/learning.md): review answers outside lesson sessions, the
-- learner's reasoning and confidence as separate evidence (D-62). Runs inside the runner's
-- transaction; existing rows are kept. The repair rule reads misconception tags from the
-- session snapshots and the review receipts, so nothing needs a backfill.

-- One row per review answer from the review queue. The answer is also an `attempt` row
-- (mode 'review') so review memory keeps pointing at the attempt that produced it.
CREATE TABLE review_answer(
  client_event TEXT PRIMARY KEY NOT NULL,
  attempt_id TEXT NOT NULL UNIQUE REFERENCES attempt(id),
  skill TEXT NOT NULL,
  pack_id TEXT NOT NULL,
  rev INTEGER NOT NULL,
  task TEXT NOT NULL,
  kind TEXT NOT NULL CHECK(kind IN('review','delayed_transfer')),
  payload_digest TEXT NOT NULL,
  grade TEXT NOT NULL CHECK(grade IN('not_yet','assisted','weak_first_try','after_retries','first_try','delayed_transfer')),
  receipt_json TEXT NOT NULL,
  submitted_utc INTEGER NOT NULL,
  FOREIGN KEY(pack_id,rev) REFERENCES pack(id,rev));
CREATE INDEX review_answer_time ON review_answer(submitted_utc);

-- Reasoning and confidence on one answer: a session attempt or review answer
-- (`attempt_id`) or an item of an assessment run (`run_id`, `item`). Never read by grading.
CREATE TABLE answer_evidence(
  id TEXT PRIMARY KEY NOT NULL,
  attempt_id TEXT REFERENCES attempt(id),
  run_id TEXT REFERENCES assessment_run(id),
  item INTEGER CHECK(item IS NULL OR item>=0),
  topic TEXT NOT NULL,
  reasoning TEXT CHECK(reasoning IS NULL OR length(reasoning) BETWEEN 1 AND 2000),
  confidence INTEGER CHECK(confidence IS NULL OR confidence BETWEEN 1 AND 5),
  digest TEXT NOT NULL,
  recorded_utc INTEGER NOT NULL,
  CHECK((attempt_id IS NULL) <> (run_id IS NULL)),
  CHECK(run_id IS NULL OR item IS NOT NULL),
  CHECK(reasoning IS NOT NULL OR confidence IS NOT NULL));
CREATE UNIQUE INDEX answer_evidence_run_item ON answer_evidence(run_id, item) WHERE run_id IS NOT NULL;
