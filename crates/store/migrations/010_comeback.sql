-- Migration 10 (D-113): a miss comes back tomorrow, as another version of the task. Adds only:
-- no stored answer, session, card or log line is rewritten, and none is recomputed.
-- The version of the task a review answer was graded against; 0 is the task itself.
ALTER TABLE review_answer ADD COLUMN variant INTEGER NOT NULL DEFAULT 0 CHECK(variant BETWEEN 0 AND 4);
-- Misses that moved the review memory: a wrong attempt of a session, or its opened solution. A
-- session has at most one. A session without a mark is older than this rule or has no miss, and
-- its answers keep the meaning they had. A mark may outlive its attempt.
CREATE TABLE review_miss(attempt_id TEXT PRIMARY KEY NOT NULL) WITHOUT ROWID;
