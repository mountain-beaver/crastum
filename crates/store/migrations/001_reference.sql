-- Migration 1: reference/contracts/001.sql without its transaction and version lines.
-- The runner wraps every migration in one transaction and records the version itself.
-- tests/migrations.rs checks that these statements equal the reference ones.
CREATE TABLE pack(id TEXT NOT NULL, rev INTEGER NOT NULL, digest TEXT NOT NULL, body TEXT NOT NULL, PRIMARY KEY(id,rev));
CREATE TABLE attempt(id TEXT PRIMARY KEY NOT NULL, pack_id TEXT NOT NULL, rev INTEGER NOT NULL, task TEXT NOT NULL, mode TEXT NOT NULL CHECK(mode IN ('practice','exam','review')), state_json TEXT NOT NULL, correct INTEGER NOT NULL CHECK(correct IN (0,1)), hints INTEGER NOT NULL CHECK(hints>=0), submitted_utc INTEGER NOT NULL, FOREIGN KEY(pack_id,rev) REFERENCES pack(id,rev), CHECK(mode!='exam' OR hints=0));
CREATE INDEX by_task ON attempt(pack_id,rev,task,submitted_utc);
CREATE TABLE review(skill TEXT PRIMARY KEY NOT NULL, due_utc INTEGER NOT NULL, memory_json TEXT NOT NULL, last_attempt TEXT NOT NULL REFERENCES attempt(id));
CREATE TABLE resume(pack_id TEXT NOT NULL, rev INTEGER NOT NULL, task TEXT NOT NULL, state_json TEXT NOT NULL, PRIMARY KEY(pack_id,rev), FOREIGN KEY(pack_id,rev) REFERENCES pack(id,rev));
CREATE TABLE setting(name TEXT PRIMARY KEY NOT NULL,value_json TEXT NOT NULL);
