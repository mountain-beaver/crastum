-- Migration 2: reference/contracts/002.sql without its transaction and version lines.
-- The runner wraps every migration in one transaction and records the version itself.
-- tests/migrations.rs checks that these statements equal the reference ones.
CREATE TABLE thread(id TEXT PRIMARY KEY NOT NULL, subject TEXT NOT NULL, title TEXT NOT NULL, updated_utc INTEGER NOT NULL, archived INTEGER NOT NULL DEFAULT 0 CHECK(archived IN(0,1)));
CREATE TABLE session(id TEXT PRIMARY KEY NOT NULL, thread_id TEXT NOT NULL REFERENCES thread(id), pack_id TEXT NOT NULL, rev INTEGER NOT NULL, task TEXT NOT NULL, mode TEXT NOT NULL CHECK(mode IN('guided','solo','review','exam')), snapshot TEXT NOT NULL, hints INTEGER NOT NULL DEFAULT 0 CHECK(hints>=0), seq INTEGER NOT NULL DEFAULT 0 CHECK(seq>=0), phase TEXT NOT NULL, CHECK(mode NOT IN('solo','exam') OR hints=0), FOREIGN KEY(pack_id,rev) REFERENCES pack(id,rev), UNIQUE(thread_id,id));
CREATE TABLE thread_state(thread_id TEXT PRIMARY KEY NOT NULL REFERENCES thread(id), session_id TEXT NOT NULL, note TEXT NOT NULL, draft TEXT NOT NULL, scene_json TEXT NOT NULL, view_json TEXT NOT NULL, seq INTEGER NOT NULL CHECK(seq>=0), FOREIGN KEY(thread_id,session_id) REFERENCES session(thread_id,id));
CREATE TABLE submission(attempt_id TEXT PRIMARY KEY NOT NULL REFERENCES attempt(id), session_id TEXT NOT NULL REFERENCES session(id), client_event TEXT NOT NULL UNIQUE, payload_digest TEXT NOT NULL, result_json TEXT NOT NULL);
CREATE TABLE message(id TEXT PRIMARY KEY NOT NULL, thread_id TEXT NOT NULL REFERENCES thread(id), ordinal INTEGER NOT NULL, kind TEXT NOT NULL, body TEXT NOT NULL, attachment_json TEXT, attempt_id TEXT REFERENCES attempt(id), status TEXT NOT NULL, UNIQUE(thread_id,ordinal));
CREATE INDEX thread_recent ON thread(subject,updated_utc);
CREATE TABLE plan(rev INTEGER PRIMARY KEY, parent_rev INTEGER REFERENCES plan(rev), goal TEXT NOT NULL, budget_minutes INTEGER NOT NULL CHECK(budget_minutes>0), status TEXT NOT NULL CHECK(status IN('draft','active','archived')), data_json TEXT NOT NULL);
CREATE UNIQUE INDEX one_active_plan ON plan(status) WHERE status='active';
CREATE TABLE plan_node(rev INTEGER NOT NULL REFERENCES plan(rev), node_id TEXT NOT NULL, minutes INTEGER NOT NULL CHECK(minutes>0), body_json TEXT NOT NULL, PRIMARY KEY(rev,node_id));
CREATE TABLE diagnostic_evidence(id TEXT PRIMARY KEY NOT NULL, skill TEXT NOT NULL, attempt_id TEXT REFERENCES attempt(id), outcome TEXT NOT NULL CHECK(outcome IN('pass','retry','unknown')));
CREATE TABLE skill_preference(skill TEXT PRIMARY KEY NOT NULL, enabled INTEGER NOT NULL CHECK(enabled IN(0,1)), CHECK(skill!='audit' OR enabled=1));
CREATE TABLE source_record(id TEXT PRIMARY KEY NOT NULL, digest TEXT NOT NULL, name TEXT NOT NULL, text_body TEXT NOT NULL);
CREATE TABLE assessment_run(id TEXT PRIMARY KEY NOT NULL, session_id TEXT NOT NULL REFERENCES session(id), cursor INTEGER NOT NULL CHECK(cursor>=0), state_json TEXT NOT NULL, finished_utc INTEGER);
