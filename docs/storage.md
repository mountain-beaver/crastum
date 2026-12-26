# Storage

Stage 03. The learner's durable data lives in one SQLite database owned by the crate
`atlas-store` and opened by the desktop host (`desktop/src/store.rs`). The UI reaches it
only through the typed Tauri commands listed under [Commands](#commands): there is no
generic query, no SQL and no file path from the page. Backups use the JSON format in
[export-schema.md](export-schema.md). Since stage 02 the UI calls these commands through
the native adapter of its content port; the web demo keeps the same shapes in browser
storage. Both adapters and the learner messages for every error code are described in
[ui-data.md](ui-data.md).

## Location

- Linux: `$XDG_DATA_HOME/crastum/atlas.sqlite3`, normally `~/.local/share/crastum/` (D-107;
  the file keeps its earlier name).
  Other platforms: the platform data directory (Tauri `path().data_dir()`) joined with
  `crastum`.
- `CRASTUM_DATA_DIR=<absolute path>` overrides the folder (tests, disposable or portable
  profiles); `ATLAS_DATA_DIR` still works, the new name wins. A relative path is refused (`invalid`); an empty value is ignored.
- The folder is created with mode `0700`. Next to the database: SQLite's `-wal` and `-shm`
  files and `backups/` (safety copies, see [Backup](#backup)).
- First start after the rename: when the folder holds no database and the earlier one (`atlas`
  beside it) does, its data is copied (`atlas_store::relocate`). SQLite never opens the
  earlier folder: the bytes of the database and its `-wal` are copied and compared, SQLite
  recovers the copy, `VACUUM INTO` writes the new file, `integrity_check` passes, then it is
  published under its name in one step. The earlier folder is never changed or deleted; a
  damaged or newer one is a typed error and leaves nothing behind. With an override set
  nothing is moved.
- `logs/`: `crastum.log` and two older files, codes and metadata only.
- Credentials are never stored here (D-32): no tutor keys, no tokens, in the database or
  in exports.
- The store opens on a background thread after the window exists, so a migration or a
  locked database never delays the first frame; commands issued meanwhile wait for it.
- If the store cannot be opened (newer schema, read-only folder, corrupt file) the window
  still opens; `store_status` and every store command return the typed reason, and the
  file is left untouched. A retryable failure (`busy`, `storage_full`, `write_failed`) is
  retried by the next command, so a retry button in the UI can succeed without a restart.

## Schema

Tables come from the reference migrations (`reference/contracts/001.sql`, `002.sql`) plus
`003_atlas.sql`, for stage 04 `004_learning.sql`, for stage 05ui `005_tutor.sql` for stage MVP `006_ui_state.sql` and for MVP v2 `007_mvp2.sql`, `008_sync.sql`, `009_practice.sql`, `010_comeback.sql` and `011_places.sql` (schema version 11):

| Table | Holds |
|---|---|
| `thread` | Lesson threads and the learner's own topics (`kind` = `lesson` / `own`), title, subject, topic, archive flag; since schema 7 `pinned` and `chat_mode` (`explain` / `guided` / `solo`). The time of the last activity is `updated_utc`. Since schema 11 the place: `place_subject` and `folder_id` (the learner's choice), `label_subject` and `search_words` (given by a model once; their presence is the mark "named"). The old `subject` stays as it was written and is no longer shown. |
| `thread_state` | Per thread: private note, unsent draft, scene and view JSON, `seq`, the open session. |
| `message` | Conversation messages in order (`ordinal`), learner / tutor / system, `complete` / `interrupted`, optional attachment, the attempt a system message records. |
| `pack` | Packs by `(id, rev)` with digest and canonical body. Built-in packs (`atlas.*`) are registered at every start and are authoritative. |
| `session`, `attempt`, `submission` | Learning sessions: the core `Session` snapshot (hints and the draft inside it, re-validated on load against its pack with the core's `verify_against`), one row per attempt and one submission row with the core receipt. |
| `review` | Review memory per skill: the core's FSRS state since stage 04 (docs/learning.md); stage 03 fixed-delay states are read and continue under FSRS. |
| `review_answer` | Stage 04: one row per review-queue answer, keyed by `client_event`, with its `attempt` row (mode `review`, id `a-` + 40 hex of SHA-256 over `review answer\n` and the event), kind, grade, request digest and the core receipt. |
| `answer_evidence` | Stage 04 (D-62): reasoning (1–2 000 characters) and confidence (1–5) per answer, keyed `attempt:<id>` or `run:<id>:<item>`, with its topic. Never read by grading. |
| `assessment_run` | Exams and checks, including interrupted ones: core snapshot, cursor, unsent answer, finish time. |
| `plan`, `plan_node` | The plan book: immutable revisions with their nodes, the active one. |
| `note` | Library notes about a topic or a thread. |
| `setting`, `skill_preference` | Preferences: theme, grid, study mode, interface language (`locale`: `auto`, `en`, `ru`), skills turned off (the audit skill cannot be turned off). `de`, `es` and `pt-BR` stand in `interface_language` and `locale` is absent meanwhile: older builds take an unknown `locale` for damage but pass over an unknown name, so after a downgrade they follow the system. `interface_language` belongs to the device (`crates/store/src/device.rs`): it is in no backup and no sync object, and Replace keeps it unless the backup names a language. A `locale` that is there counts more. The commands show one field, `locale`, with all six values. |
| `sync_*`, `review_log`, `review_baseline` | Schema 8: the sync journal ([sync.md](sync.md)): clocks, outbox, sealed batches, read positions, what waits, the bucket address and vault id, and what review memory is recomputed from. Never a key or the passphrase; no backup carries these tables. |
| `schema_migration`, `store_meta` | Applied migrations with SHA-256 and time; `data_rev` and `last_saved_utc`. |
| `tutor_setting` | Tutor settings as JSON by key: `providers` (profiles: id, kind, label, endpoint, model; never a key), `slots`, `keyring` (the opt-in flag), `claude_ready` (start Claude Code while typing, off by default), `auto_off` (program kinds the learner removed: they do not connect themselves, D-130), `instructions` (instruction overrides by skill). An app older than a kind in `providers` (`opencode_cli`, 2026-12-25) reads none of the connections and leaves them as they are; going back to a newer one brings them back. |
| `meter_record` | One row per model request (every `tutor_run`, every draft attempt): request ID, skill, provider kind, model, outcome, reason `code`, duration, usage and cost JSON, time. Never payload, reply or learner text. |
| `generated_pack` | Generated packs by `(pack_id, rev)` (FK to `pack`): digest and the `GeneratedRecord` JSON (origin, generated flag, placement that cleared it). Saved with the pack body in one transaction; a digest mismatch is refused. |
| `practice_pack` | Since schema 9: the topic a generated pack of "Check understanding" was made in, by `(pack_id, rev)`. Goes with its `generated_pack` row. |
| `folder` | Since schema 11 (D-118): the learner's folders: name, subject, `test_date` (`YYYY-MM-DD`, the learner's calendar), creation time. A deleted one keeps its row (`deleted` = 1, no name), so its topics keep its subject. |
| `goal` | Since schema 11: goals with their route (`steps_json`: the steps with `known` and `thread_id`), subject, folder. |
| `task_mark` | Since schema 12 (D-135): one row per task (`pack/task`) the learner took out of the review or put back: `withdrawn`, reason (`answer`, `unclear`, `off_topic`), time. Synchronised. History, `review` and `review_log` are not touched: the readers leave the task out (`crates/core/src/withdrawn.rs`). |
| `thread_aside` | Since schema 12: what a topic keeps on this device beside its conversation, as JSON under `check`, `answer`, `points` or, since schema 13, `recap` (the summary of older turns, written and read only by the host), at most 256 KB each. Never in a backup, a sync batch or a log; goes with the topic. The points that are not proved go into the next request for tasks (D-134). |
| `ui_state` | Stage MVP (D-98): the working state of screens that keep their own, as text by key. The settings of the update check live here. Stores of earlier versions also hold the keys of the first Studio screen (`atlas.learn.wheel.v1.thread`, `atlas.learn.wheel.v1`, `atlas.dev.sine-v3-draft` and digest-suffixed copies): nothing reads them now and nothing deletes them. Keys start with `atlas.` and use `a-z 0-9 . _ -`, at most 96 bytes; a value is at most 4 MiB; at most 64 keys. The core re-validates the sessions when the screen reads them. |
| `resume`, `source_record`, `diagnostic_evidence`, views | From the reference migrations, unused by stage 03 (kept for the later stages that own them). |

Limits are enforced before any write (`crates/store/src/model.rs`): IDs 1 to 64 of
`A-Z a-z 0-9 . _ -`; titles 200 characters; labels 80; texts 64 KiB; drafts 16 KiB;
state JSON 16 KiB and depth 8; a message attachment 160 KiB (a reply carries its visuals); 10 000 messages per thread.
A folder name has at most 60 characters, a goal name 80, `about` 200, a step title 60; a goal has 1 to 12 steps of 5 to 240
minutes, each requiring only earlier ones; a topic has at most 12 search words of 40 characters; 500 folders and 200 goals can be
made on a device (what arrives by sync is not counted). The rules are in `atlas_core::places` and `atlas_core::goals`.

## Deleting a thread

`thread_delete` removes, in one transaction, the thread with its messages, working state,
sessions, their attempts and evidence, and its assessment runs. Two things the learner keeps
apart from the thread stay: library notes (their `thread_id` becomes null) and review cards.
A card names the attempt that produced it (`review.last_attempt`), so that one `attempt` row
stays too and travels in a backup as `kept_attempts`; when an older backup brings the thread
back, the row belongs to its session again. The questions of "Check understanding" made in the
thread go too, except a pack with a review card, one used elsewhere, and one the sync knows
(docs/sync.md). Packs saved before schema 9 have no link and stay. Pinning a thread and changing its mode are not
activity: they leave `updated_utc` alone.

## Migrations

- Migrations are compiled in (`crates/store/migrations/`) and applied in order, each in
  its own immediate transaction together with its `schema_migration` row and
  `PRAGMA user_version`, so a failure leaves the previous version intact.
- After each migration `PRAGMA foreign_key_check` must be empty, or the migration rolls
  back.
- Before migrating an existing database a copy is written to
  `backups/pre-migration-v<from>-<time>.sqlite3` (`VACUUM INTO`).
- A database whose `user_version` is newer than this build supports is refused before
  any read-write connection exists, with `unsupported_version` (`detail`:
  `{"error": "newer_schema", "found", "supported"}`). The version is read from the file
  header and, when a non-empty `-wal` is present (a crash image may hold the newer
  version only there), through a read-only connection, which never checkpoints. The
  folder and its files are not modified, in WAL mode too (tests
  `newer_schema_in_wal_mode_*`, `newer_schema_still_in_the_wal_*`).
- `SCHEMA_VERSION` is 13. `013_thread_recap.sql` rebuilds `thread_aside` with every row, because SQLite cannot change its `CHECK`. `012_task_mark.sql` only adds two tables and their triggers (tests in `crates/store/tests/marks.rs`).
  `011_places.sql` only adds: no stored row changes, a topic without a place has none (tests in
  `crates/store/tests/places.rs`). (stage 04 added `004_learning.sql`, stage 05ui `005_tutor.sql`; tests in
  `crates/store/tests/tutor_store.rs`, `migration_five_*`). Tests: `crates/store/tests/migrations.rs` (order, adoption of a
  reference database, failed migration rollback, newer-schema refusal).
- The indexes `message_attempt` and `answer_evidence_attempt` are made at each open when they are missing, without a
  new schema version: an earlier build opens the file as before. A failure to make them does not stop the start (tests
  `*_attempt_indexes` in `crates/store/tests/migrations.rs`).

## Writes

- Every write is one `BEGIN IMMEDIATE` transaction: all rows of a change commit together or
  none do. A write that changed something bumps `data_rev` and `last_saved_utc` in the
  same transaction; a no-op (for example a replayed submission) commits nothing.
- WAL journal, `synchronous=FULL`, foreign keys on, busy timeout 2 s, one writer (the
  host serialises calls behind one lock; every call runs on a blocking worker, never the
  event loop).
- Idempotence: the attempt ID is derived from the session and the client event
  (`a-` + SHA-256 prefix), so a duplicated delivery of `attempt_submit` replays the stored
  receipt with `replayed: true` and writes nothing. `thread_create`, `message_append`,
  `session_begin` and `run_start` are idempotent for the same content and a `conflict`
  for another content under the same ID. Beginning an existing session again also
  selects it as the thread's current session. The seed is part of a session's and a
  run's identity; when the UI sends none, the host derives it from the ID, so a retried
  request stays the same request. `thread_state_save` and `draft_save` refuse an
  older `seq` as `stale`.
- Sessions and runs are stored as core snapshots and re-validated on load; a snapshot
  that no longer matches its pack (changed digest) opens as `corrupt` instead of being
  trusted.

## Failures

Every failure is a typed error. Commands return
`{ code, message, retryable, detail? }` (`message` is English, without paths or learner
text; `detail` is the store error as JSON).

| `code` | Meaning | Retryable |
|---|---|---|
| `unsupported_version` | The database or backup is from a newer Atlas. | no |
| `not_backup` | The file is not an Atlas backup, is damaged, too large (96 MiB, or too many values) or too deep. | no |
| `too_large` | The export would exceed what a restore accepts; nothing is written. `detail.error` is `too_large` (96 MiB: `detail.bytes`, `detail.limit`) or `too_many_values` (`detail.found`, `detail.limit` count values or objects). | no |
| `invalid` | A field breaks a limit or a rule (`detail.field`, `detail.reason`). | no |
| `not_found` | The thread, session, run, note, staged backup or plan proposal does not exist. | no |
| `conflict` | Another content already holds this identity, a stale preview token, or a pack conflict. | no |
| `stale` | An older `seq` than the stored one. | no |
| `storage_full` | The disk is full (SQLite `SQLITE_FULL` or `ENOSPC`). | yes |
| `read_only` | The folder or file cannot be written. | no |
| `busy` | Another process holds the database longer than the busy timeout. | yes |
| `corrupt` | The file or a stored snapshot fails validation. | no |
| `write_failed` | Any other write failure; the transaction was rolled back. | yes |
| `unavailable` | The store could not be opened (no data directory, cannot open). | no |
| `session`, `assessment`, `plan`, `pack` | The core refused the operation (`detail.cause`). | no |
| `file_failed` | Reading or writing the file chosen in a dialog failed. | yes |
| `internal` | The host lost a worker thread (never expected). | yes |
| `tutor` | The tutor refused the request; `detail.reason` is a reason code of [tutor.md](tutor.md) ("Reason codes"), for example `cli_not_installed`, `keyring_failed` (a keyring entry could not be removed; nothing changed), `bad_request_id`, `consent_digest_mismatch`, `override_invalid`, the PDF codes `not_pdf`, `no_text`, `too_large`, or a `ClearError` tag of `generated_clear` (`goal_not_passed`, ...). | no |

Failed writes are tested with a fault hook compiled only into debug and test builds
(`Store::inject_failure`, `FailPoint`): the gate checks that a release build does not
compile it. `crates/store/tests/failures.rs` covers a real full disk
(`max_page_count`), a read-only folder, a busy lock, faults between the attempt row and the
receipt, inside thread-state writes, halfway through a restore and before commit; after
each, the data equals the state before the call.

## Backup

- `backup_export` writes the whole store as JSON ([export-schema.md](export-schema.md)) to
  a file the learner picks in the native save dialog (suggested
  `atlas-backup-YYYY-MM-DD.json`). The file is written to a temporary name in the same
  folder, synced and renamed, so a crash never leaves a half-written backup. The
  temporary name is random and created exclusively (an existing entry or symlink is never
  followed), with mode `0600`, which the final file keeps; the same applies to Markdown
  exports. An export larger than a restore accepts (96 MiB of exact bytes, 6,000,000
  values or 1,000,000 objects) is refused with `too_large` before any file is written.
  The export reads on a second, read-only connection, so the app goes on reading and
  writing while a large history is serialised; the file holds the state at its first read.
- `thread_export_markdown` writes one thread as Markdown (D-61 research row): title,
  subject, dates, private note, draft, conversation and attempts. Titles and subjects are
  escaped, messages of the learner and the draft sit in fenced blocks; replies and the note
  stay Markdown that is safe in another viewer (`crates/store/src/markdown_reply.rs`); exam
  correctness stays withheld as in the app. The file is named after the topic.
- Folders, places, names and goals are in the backup (`places`, version 6 with schema 11). Without any the file stays version 5 or
  4, so older apps restore it. A merge adds missing folders and goals, takes the place of a topic it adds, and lists what differs in
  `conflicts.folders`, `conflicts.goals` and `conflicts.threads`.
- Marks on tasks are in the backup (`task_marks`, version 7 with schema 12), as is an answer "I don't know". A backup without either
  is byte for byte what the version before wrote. A merge keeps the mark that is here and adds the missing ones.
- Not in the backup (stage 05ui): `tutor_setting`, `meter_record`, `generated_pack` and `practice_pack`.
  Provider profiles, slots, instruction overrides, the cost history and the generated
  records stay on this device; a replace restore keeps them. A generated pack used by an
  exported session travels as an ordinary pack body, so on another device it loses its
  "generated" label and placement record (limitation; test
  `backups_carry_no_tutor_settings_meter_rows_or_generated_records`). Keys are never in
  the store, so never in a backup either.
- Safety copies: `backups/pre-migration-v<n>-<time>.sqlite3` before a migration,
  `backups/before-restore-<time>.sqlite3` before a replace and
  `backups/before-sync-<time>.sqlite3` before the first sync. They are never deleted by the app.
- Daily copies: `backups/daily-<time>.sqlite3`, one a day, the newest seven kept. The host makes
  one 20 seconds after the start and looks again every hour (`desktop/src/copies.rs`), on a
  thread and a read-only connection of its own, so nothing waits for it. Every record is read
  first: a damaged database makes no copy and removes none (`daily_copy_failed` in the log). An
  empty store makes none. A topic the learner deleted is still in the copies of the days before.
- Every copy is written as `<name>.part`, synced and then renamed: a file without `.part` is whole.

### Taking a copy back

Import takes a copy like a JSON backup: `backup_preview` knows it by its first bytes, reads it
into memory (at most 512 MiB) and brings an earlier schema up to date there. The file is only
read. What a JSON backup does not carry (tutor settings, costs) is not taken from a copy either.

When single records are damaged, export and merge are refused (`corrupt`) and replace works. When
the database does not open at all, no command works, Import included. Then by hand: quit Crastum,
move `atlas.sqlite3`, `atlas.sqlite3-wal` and `atlas.sqlite3-shm` to another folder, start
Crastum, and import the newest good file of `backups/` with "Replace". A database file of length 0
beside copies or a WAL is refused as `corrupt`, because SQLite would take it for a new one.

## Restore

Same semantics as the Settings import dialog of D2:

1. `backup_preview` opens the native open dialog, reads at most 96 MiB (or a database copy, above), checks format,
   version, digest and limits, loads the backup into an in-memory staging store (every
   snapshot re-validated by the core, every reference by SQLite) and returns a preview:
   counts here and in the backup, what a merge would add, conflicts, packs it would add
   and learner packs a replace would overwrite, plus a `token`.
2. `backup_restore { token, mode }` applies one choice:
   - `keep`: nothing changes.
   - `merge`: keep everything here, add only what is missing (whole threads with their
     state, messages and sessions; notes; runs; the plan if there is none; preferences that
     are not set; review answers and evidence new here, and review memory of skills not
     held yet). A review answer under an event both sides hold, and evidence of one answer
     with other values, keep the local record and are listed as `conflicts.review_answers`
     and `conflicts.evidence`; the backup's evidence never attaches to a different answer.
     Refused while learner packs conflict.
   - `replace`: the backup becomes the whole state; preferences it does not set return to
     defaults. A safety copy is written first. Reference tables the export does not carry
     yet (`resume`, `source_record`, diagnostic evidence without an attempt) are kept.
   - A merge that adds nothing (the backup is already merged) writes nothing and
     returns `changed: false`.
3. The token is bound to the backup and to `data_rev`: if anything was written after the
   preview, the restore is refused (`conflict`) and the learner previews again. The
   preview computes counts, comparison and token in one read transaction; the restore
   checks the token, the comparison and the pack plan again inside its `IMMEDIATE` write
   transaction, so another process writing after the preview or after the safety copy is
   never overwritten (a replace may then leave a redundant safety copy).

Pack rules: only packs referenced by imported sessions and runs are imported. Built-in
packs (`atlas.*`) are authoritative: a backup may carry one only with exactly the digest
of a built-in revision this build knows (shipped now, or a retired revision registered
with its digest); any other body, revision or `atlas.*` identifier is listed in
`conflicts.packs` and `new_packs[].allowed = false`, and merge and replace are refused.
After every merge or replace the shipped built-ins are written again in the same
transaction.

## Commands

All commands are granted to the `main` window by `desktop/capabilities/main.json`
(`allow-<command>`, nothing else: no plugin permissions; the dialog plugin is called by
the host only). JavaScript: `invoke(name, { request })` for commands with a request,
`invoke(name)` otherwise. Requests are snake_case objects; unknown fields are refused.
Times are UTC milliseconds set by the host.

| Command | `request` | Returns |
|---|---|---|
| `sine_height` | (D1) `{ angleDeg }` as a plain argument | number |
| `pack_list` | none | key-free `PackSummary[]` of the built-in packs (stage 02; the web demo's `packCatalog` returns the same) |
| `store_status` | none | `{ schema_version, supported_version, data_rev, last_saved_utc, inventory }` |
| `thread_list` | `{ include_archived? }` | `ThreadRow[]`, pinned first, then the latest activity: every field always there, `subject`, `folder_id` and `search_words` may be null ([ui-data.md](ui-data.md)) |
| `thread_create` | `{ id, subject, title, kind: "lesson"\|"own", topic? }` | `ThreadRow` |
| `thread_open` | `{ thread_id }` | `{ thread, state, messages, session, session_error, runs, run_errors }` (a session or run that fails validation is reported, the thread still opens) |
| `thread_rename` | `{ thread_id, title }` | `ThreadRow` |
| `thread_archive` | `{ thread_id, archived }` | `ThreadRow` |
| `thread_delete` | `{ thread_id }` | null; see Deleting a thread |
| `thread_pin` | `{ thread_id, pinned }` | `ThreadRow` |
| `thread_set_mode` | `{ thread_id, mode: "explain"\|"guided"\|"solo" }` | `ThreadRow` |
| `thread_state_save` | `{ thread_id, seq, note, draft, scene, view }` | `ThreadState` |
| `message_append` | `{ id, thread_id, kind, body, attachment?, status }` | `Message` |
| `message_search` | `{ query }` | `[{ thread_id, message_id, snippet }]`, at most 8 and 3 of one thread; the text as the screen shows it, archived threads left out |
| `note_list` | none | `Note[]` |
| `note_save` | `{ id, topic?, thread_id?, body, base? }` | `Note`. `base` is the text the screen started from: with the sync on, a text that arrived meanwhile stays beside the new one ([sync.md](sync.md)) |
| `note_delete` | `{ note_id, base? }` | null, or the `Note` that is left when a text had arrived that `base` did not show |
| `preferences_get` | none | `{ theme, grid, mode, skills_off, plan_view, locale }` |
| `preferences_update` | `{ theme?, grid?, mode?, skills_off?, plan_view?, locale? }` | `Preferences` |
| `session_begin` | `{ thread_id, session_id, pack_id, pack_rev, task_id, mode, seed? }` | `{ thread_id, view, task }`; selects the session for the thread |
| `session_open` | `{ session_id }` | `{ thread_id, view, task }` |
| `draft_save` | `{ session_id, seq, scene }` | stored `seq` |
| `hint_request` | `{ session_id, client_event }` | core `Help`: `{ level, content, replayed }`. The core decides the level; the same event returns the same record |
| `solution_offer` | `{ session_id }` | the session as `session_open` returns it, waiting for the confirmation; refused while a lower help level is left |
| `solution_decline` | `{ session_id }` | the same; without a pending offer nothing changes |
| `solution_confirm` | `{ session_id, client_event }` | core `Help`, recorded before it is shown; the same event returns the same record |
| `attempt_submit` | `{ session_id, client_event, answer }` | `{ receipt, replayed, next }` |
| `run_start` | `{ run_id, thread_id?, kind, pack_id, pack_rev, seed? }` | `RunStatus` (the same request again returns the run as it is now) |
| `run_status` | `{ run_id }` | `RunStatus` |
| `runs_open` | none | `RunStatus[]` (interrupted exams) |
| `run_pending_save` | `{ run_id, text }` | `RunStatus` |
| `run_answer` | `{ run_id, answer }` | `RunStatus` |
| `run_finish` | `{ run_id }` | core `AssessmentResult` |
| `plan_get` | none | core `PlanBook` |
| `plan_propose` | `{ goal, constraints, nodes }` | core `Proposal` (held by the host) |
| `plan_propose_placement` | `{ passed }` | core `Proposal` (held by the host) |
| `plan_apply` | `{ completed? }` | new `PlanRev`; applies the held proposal |
| `plan_undo` | none | `PlanRev` |
| `backup_export` | none (native save dialog) | `{ file_name, bytes }` or null if cancelled |
| `thread_export_markdown` | `{ thread_id }` (native save dialog) | `{ file_name, bytes }` or null |
| `backup_preview` | none (native open dialog) | `RestorePreview` or null if cancelled |
| `backup_restore` | `{ token, mode: "keep"\|"merge"\|"replace" }` | `{ mode, changed, safety_copy, inventory }` |
| `backup_discard` | none | null (drops the staged backup) |
| `diagnostics_export` | none (native save dialog) | `{ file_name, bytes }` or null if cancelled; versions, counts and the log without content, keys or personal paths |
| `folder_list` | none | `Folder[]`, oldest first |
| `folder_save` | `{ id?, name, subject, test_date }` | `Folder`. Its topics follow it to another subject |
| `folder_delete` | `{ id }` | null. The topics and goals stay, in its subject |
| `thread_place` | `{ thread_id, subject, folder_id }` | null. A folder decides the subject |
| `skill_list` | `{ day_start_utc }` | `SkillRow[]` |
| `task_withdraw` | `{ pack_id, task_id, reason: "answer"\|"unclear"\|"off_topic" }` | null; the task leaves the review (D-135) |
| `task_restore` | `{ pack_id, task_id }` | null |
| `withdrawn_list` | none | `[{ pack_id, task_id, title, prompt, reason, withdrawn_utc }]`, the latest first; `reason` is null for one of a later build |
| `thread_aside_get` | `{ thread_id, key: "check"\|"answer"\|"points" }` | the JSON kept under the key, or null |
| `thread_aside_put` | `{ thread_id, key, value }` | null; a null `value` forgets it. This device only |
| `goal_list` | `{ day_start_utc }` | `Goal[]`, oldest first |
| `goal_save` | `{ id?, draft, folder_id, day_start_utc? }` | `Goal`. Steps keep their marks by identifier |
| `goal_step` | `{ goal_id, step_id, known?, thread_id?, day_start_utc? }` | `Goal` |
| `goal_delete` | `{ id }` | null |
| `goal_draft` | `{ request_id, goal, subject, folder_id, ui_locale }` | `{ status: "ready", draft }` or `{ status: "failed", code }` (docs/tutor.md) |
| `goal_draft_cancel` | `{ request_id }` | null |
| `topic_label` | `{ request_id, thread_id, ui_locale }` | `{ status: "ready", title, subject }`, `{ status: "skipped", code }` or `{ status: "failed", code }` (docs/tutor.md) |
| `review_queue` | `{ limit?, day_start_utc?, scope?, ahead? }` | the review queue (docs/learning.md, "Native API"; [ui-data.md](ui-data.md), "Subjects, folders and goals") |
| `review_answer` | `{ pack_id, pack_rev, task_id, kind, client_event, answer, evidence? }` | `{ receipt, replayed }` |
| `attempt_submit_with_evidence` | `{ session_id, client_event, answer, evidence? }` | as `attempt_submit` |
| `run_answer_with_evidence` | `{ run_id, answer, evidence? }` | `RunStatus` |
| `calibration` | none | `TopicCalibration[]` |
| `knowledge_map` | `{ pack_id, pack_rev }` | `KnowledgeMap` |
| `plan_graph` | `{ done? }` | `PlanGraph` |
| `mixed_check_start` | `{ run_id, thread_id?, kind, packs, per_pack?, seed? }` | `RunStatus` |
| `lab_pack` | none | `PackSummary` of the solids lab |
| `lab_reading` | `{ shape, radius_cm, height_cm, slice_percent }` | `{ measurements, table }` |
| `chat_send` | `ChatRequest` (docs/tutor.md, Free chat), `onEvent` | `{ route: "unavailable", code }` or `{ route: "finished", code, messages, stored }` |
| `chat_cancel` | `{ request_id }` | null |
| `chat_ready` | `ChatRequest` as it would be sent now | null; starts Claude Code ahead when that is turned on, stores and sends nothing |
| `practice_from_thread` | `{ request_id, thread_id, count }` | `{ route, ... }` (docs/tutor.md, Check understanding) |
| `practice_grade_rubric` | `{ request_id, thread_id, prompt, key_points, learner_answer }` | the same routes |
| `practice_begin` | `{ thread_id, session_id, pack_id, pack_rev, task_id }` | the opened session |
| `tutor_program_pick` | none | `{ path }` or null |
| `open_link` | `{ url }` | null |
| `tutor_config_get` | none | `TutorConfig { providers, slots, keyring, claude_ready, kinds, price_table_date }` |
| `tutor_provider_save` | `{ id, kind, label, endpoint, model }` | `ProviderView` (`openai_compatible` and `open_ai_compatible` both accepted; a change of kind or endpoint origin forgets the profile's key) |
| `tutor_provider_remove` | `{ id, undo? }` | null (also drops its key and slot bindings). Removing the last profile of Claude Code or Codex keeps it from connecting itself, except with `undo` (the page takes back a connection that failed) |
| `tutor_connect_found` | none | `{ connected, programs: [{ kind, code, plan, off }] }`: connects Claude Code, Codex and OpenCode when they are signed in (D-130, D-131) |
| `tutor_subscriptions` | none | `[{ kind, plan, models: [{ id, name }], limits: [{ minutes, used, resets_utc }] }]` of the connected programs; not stored (D-130) |
| `tutor_key_set` | `{ id, key }` | `ProviderView` (key in memory, and in the OS keyring when enabled; never echoed, logged or stored in SQLite) |
| `tutor_key_clear` | `{ id }` | `ProviderView` |
| `tutor_keyring_set` | `{ enabled, consent }` (`consent: true` needed to enable) | `KeyringView { available, enabled }` |
| `tutor_claude_ready_set` | `{ enabled }` | the stored switch; off also ends a waiting program |
| `tutor_slots_set` | `{ strong?, cheap?, vision? }` (absent keeps, null unbinds) | `SlotsView` |
| `tutor_test` | `{ id }` | `{ code, models? }` (no learner text sent) |
| `tutor_skills_get` | none | `SkillInfo[]` (20 skills; check, output and payload keys are read-only) |
| `tutor_instruction_set` | `{ skill, text }` (`text: null` resets) | `SkillInfo` |
| `tutor_ask` | `{ request_id, skill, thread_id?, session_id?, learner_text }`, `onEvent` | `{ route: "local", skill, output }`, `{ route: "unavailable", code }` or `{ route: "finished", outcome, record, session }`; streams `TutorEvent`s |
| `tutor_cancel` | `{ request_id }` | null (cancels a run) |
| `tutor_meter_get` | none | `{ session, all_time, recent, price_table_date }` |
| `draft_ask` | `{ request_id, topic, goal?, level?, source? }`, `onEvent` | `{ route: "unavailable", code }` or `{ route: "finished", outcome, code, attempts, max_attempts, pack?, problems? }`; streams `DraftEvent`s; the accepted pack is held until saved or discarded |
| `generated_save` | `{ pack_id }` | `GeneratedItem` (pack and record in one transaction) |
| `generated_discard` | `{ pack_id }` | null |
| `generated_list` | none | `GeneratedItem[]` |
| `generated_clear` | `{ pack_id, run_id }` | `GeneratedItem` (`tutor` with the `ClearError` tag in `detail.reason` otherwise) |
| `pdf_import` | none (native open dialog, `*.pdf`, 32 MiB) | `{ file_name, pages, text, truncated, bytes }` or null (`tutor` with `not_pdf`, `no_text`, `too_large`) |
| `sync_config_get`, `sync_test`, `sync_config_save`, `sync_now`, `sync_status`, `sync_disconnect`, `sync_watch` | see [sync.md](sync.md), Commands | |

The Rust types are in `crates/store/src/model.rs`, `learning.rs`, `study.rs`, `export.rs`,
`desktop/src/commands.rs`, `desktop/src/commands_learning.rs` (stage 04) and `desktop/src/tutor/` (stage 05ui); the gate fails if a command in `desktop/build.rs` is missing
from this table or from the capability.

### Debug-only hooks

Compiled only with `debug_assertions` (absent from release builds):
`ATLAS_SMOKE_EXIT_MS`, `ATLAS_SMOKE_ROUTE`, `ATLAS_SMOKE_THEME` (D1/D2 smoke) and
`ATLAS_SMOKE_STORE=save|verify|answer|reopen`, used by
`automation/lib/native_store_smoke.sh`. `save` and `verify` (stage 03) send the lesson
slider value through `thread_state_save` for the thread `t-store-smoke` and read it back
after a restart. `answer` and `reopen` (stage 02) only move the focus in the real UI:
the answer, Enter and the note are X11 key presses; the host quits after `note_save`, and
after the restart the UI's own state (the next task, the note) is reported in the
document title.
Stage 05ui adds `ATLAS_SMOKE_TUTOR="<kind>|<endpoint>|<model>"` (kind `openai_compatible`
or `ollama`, a plain-http loopback endpoint only): an in-memory profile `p-smoke`, bound to
the strong and cheap slots, never persisted. `ATLAS_SMOKE_STORE=tutor` only moves the focus
(to `tutor-ask-hint` when enabled) and reports progress in the
document title (`smoke-tutor focus=hint`, finally
`smoke-tutor done code=<code>` once a model message is done, which ends the run).
`Store::inject_failure` and `Store::limit_pages` exist only in debug and test builds.

### Tutor keys and the fixture host (stage 05ui)

- A key is held in memory per profile and bound to the profile's kind and endpoint origin
  (scheme, host and effective port; for a CLI the program path). A key is used only while
  its binding equals the profile's current binding; saving the profile with another kind
  or origin forgets the key (memory and keyring). The OS keyring (`keyring` crate: Secret
  Service, Keychain, Credential Manager) is used only after the separate consent;
  `available: false` when the platform has none. A keyring entry holds the key together
  with its binding (`{kind, origin, key}`); an entry bound elsewhere, or in another format,
  is never loaded and is removed. While the keyring is on, a failed removal refuses the
  change (`tutor` / `keyring_failed`: profile edit, profile removal, turning the keyring
  off; `tutor_key_clear` still forgets the key in memory). Tests:
  `desktop/tests/tutor_security.rs` (`tutor_keyring_*`).
- CLI programs are found by the host only (`find_in_path` of `claude` in `PATH`, at save,
  at test and at send time); a path from the page is refused (`invalid`, field
  `endpoint`) and a stored path is never spawned: the program resolved now is used.
  No program in `PATH`: `cli_not_installed`. The one
  exception is a `custom_cli` profile (MVP v2): its absolute path and fixed arguments come
  from the learner; shells and launchers are refused and the program is never started
  through a shell. Tests:
  `tutor_cli_program_is_resolved_by_the_host_not_taken_from_the_page`,
  `tutor_stored_cli_profile_with_a_foreign_path_is_not_spawned`. Tests: `desktop/tests/tutor_host.rs`
  (`tutor_canary_key_never_reaches_sqlite_wal_export_errors_or_logs` scans the SQLite file,
  its WAL, the export and the host log for a planted key).
- `desktop/examples/fixture_host.rs` serves the built UI and the same command functions
  over loopback HTTP for browser tests: `cargo run -p atlas-desktop --example fixture_host
  -- --dist ui/dist --data <dir> [--pdf <file>]` prints `fixture-host listening
  http://127.0.0.1:<port>`; `POST /invoke/<command>` takes the `invoke` args and returns
  `{ok}` or `{err}` (NDJSON `{event}` lines then the final line for `tutor_run` and
  `draft_run`). Dialog commands are bridged: `backup_export` writes
  `<data>/fixture-backup.json`, `thread_export_markdown` `<data>/fixture-<thread>.md`,
  `pdf_import` reads `--pdf`, `backup_preview` returns null. No OS keyring.

### Screens' state (stage MVP)

`ui_state_load` returns every `ui_state` row as one object; `ui_state_put {key, value}` writes
one key (`value: null` deletes it).

