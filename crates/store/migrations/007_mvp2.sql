-- Migration 7 (MVP v2, session 2): the topic sidebar. A thread can be pinned and keeps the
-- tutoring mode of its chat. The time of its last activity is `updated_utc` (since migration
-- 2), so no second column is added for it. The interface language is an ordinary row of
-- `setting` ("locale"). Existing threads read as not pinned, in the `explain` mode.
-- Runs inside the runner's transaction.
ALTER TABLE thread ADD COLUMN pinned INTEGER NOT NULL DEFAULT 0 CHECK(pinned IN(0,1));
ALTER TABLE thread ADD COLUMN chat_mode TEXT NOT NULL DEFAULT 'explain' CHECK(chat_mode IN('explain','guided','solo'));
