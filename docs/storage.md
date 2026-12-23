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
`003_atlas.sql`, for stage 04 `004_learning.sql`, for stage 05ui `005_tutor.sql` for stage MVP `006_ui_state.sql` and for MVP v2 `007_mvp2.sql`, `008_sync.sql` and `009_practice.sql` (schema version 9):

| Table | Holds |
|---|---|
| `thread` | Lesson threads and the learner's own topics (`kind` = `lesson` / `own`), title, subject, topic, archive flag; since schema 7 `pinned` and `chat_mode` (`explain` / `guided` / `solo`). The time of the last activity is `updated_utc`. |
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
| `setting`, `skill_preference` | Preferences: theme, grid, study mode, interface language (`locale`), skills turned off (the audit skill cannot be turned off). |
| `sync_*`, `review_log`, `review_baseline` | Schema 8: the sync journal ([sync.md](sync.md)): clocks, outbox, sealed batches, read positions, what waits, the bucket address and vault id, and what review memory is recomputed from. Never a key or the passphrase; no backup carries these tables. |
| `schema_migration`, `store_meta` | Applied migrations with SHA-256 and time; `data_rev` and `last_saved_utc`. |
| `tutor_setting` | Tutor settings as JSON by key: `providers` (profiles: id, kind, label, endpoint, model; never a key), `slots`, `keyring` (the opt-in flag), `instructions` (instruction overrides by skill). |
| `meter_record` | One row per model request (every `tutor_run`, every draft attempt): request ID, skill, provider kind, model, outcome, reason `code`, duration, usage and cost JSON, time. Never payload, reply or learner text. |
| `generated_pack` | Generated packs by `(pack_id, rev)` (FK to `pack`): digest and the `GeneratedRecord` JSON (origin, generated flag, placement that cleared it). Saved with the pack body in one transaction; a digest mismatch is refused. |
| `practice_pack` | Since schema 9: the topic a generated pack of "Check understanding" was made in, by `(pack_id, rev)`. Goes with its `generated_pack` row. |
| `ui_state` | Stage MVP (D-98): the working state of screens that keep their own, as text by key. The settings of the update check live here. Stores of earlier versions also hold the keys of the first Studio screen (`atlas.learn.wheel.v1.thread`, `atlas.learn.wheel.v1`, `atlas.dev.sine-v3-draft` and digest-suffixed copies): nothing reads them now and nothing deletes them. Keys start with `atlas.` and use `a-z 0-9 . _ -`, at most 96 bytes; a value is at most 4 MiB; at most 64 keys. The core re-validates the sessions when the screen reads them. |
| `resume`, `source_record`, `diagnostic_evidence`, views | From the reference migrations, unused by stage 03 (kept for the later stages that own them). |

Limits are enforced before any write (`crates/store/src/model.rs`): IDs 1 to 64 of
`A-Z a-z 0-9 . _ -`; titles 200 characters; labels 80; texts 64 KiB; drafts 16 KiB;
state JSON 16 KiB and depth 8; a message attachment 160 KiB (a reply carries its visuals); 10 000 messages per thread.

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
- `SCHEMA_VERSION` is 9 (stage 04 added `004_learning.sql`, stage 05ui `005_tutor.sql`; tests in
  `crates/store/tests/tutor_store.rs`, `migration_five_*`). Tests: `crates/store/tests/migrations.rs` (order, adoption of a
  reference database, failed migration rollback, newer-schema refusal).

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
| `not_backup` | The file is not an Atlas backup, is damaged, too large (32 MiB) or too deep. | no |
| `too_large` | The export would exceed the 32 MiB a restore accepts; nothing is written (`detail.bytes`, `detail.limit`). | no |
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
  exports. An export larger than a restore accepts (32 MiB of exact bytes) is refused
  with `too_large` before any file is written.
- `thread_export_markdown` writes one thread as Markdown (D-61 research row): title,
  subject, dates, private note, draft, conversation and attempts. Titles and subjects are
  escaped, other learner text sits in fenced blocks; exam correctness stays withheld as in
  the app.
- Not in the backup (stage 05ui): `tutor_setting`, `meter_record`, `generated_pack` and `practice_pack`.
  Provider profiles, slots, instruction overrides, the cost history and the generated
  records stay on this device; a replace restore keeps them. A generated pack used by an
  exported session travels as an ordinary pack body, so on another device it loses its
  "generated" label and placement record (limitation; test
  `backups_carry_no_tutor_settings_meter_rows_or_generated_records`). Keys are never in
  the store, so never in a backup either.
- Safety copies: `backups/pre-migration-v<n>-<time>.sqlite3` before a migration and
  `backups/before-restore-<time>.sqlite3` before a replace. They are never deleted by the
  app.

## Restore

Same semantics as the Settings import dialog of D2:

1. `backup_preview` opens the native open dialog, reads at most 32 MiB, checks format,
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
| `thread_list` | `{ include_archived? }` | `ThreadSummary[]`, pinned first, then the latest activity (`pinned` and `chat_mode` are left out at their defaults `false` and `explain`) |
| `thread_create` | `{ id, subject, title, kind: "lesson"\|"own", topic? }` | `ThreadSummary` |
| `thread_open` | `{ thread_id }` | `{ thread, state, messages, session, session_error, runs, run_errors }` (a session or run that fails validation is reported, the thread still opens) |
| `thread_rename` | `{ thread_id, title }` | `ThreadSummary` |
| `thread_archive` | `{ thread_id, archived }` | `ThreadSummary` |
| `thread_delete` | `{ thread_id }` | null; see Deleting a thread |
| `thread_pin` | `{ thread_id, pinned }` | `ThreadSummary` |
| `thread_set_mode` | `{ thread_id, mode: "explain"\|"guided"\|"solo" }` | `ThreadSummary` |
| `thread_state_save` | `{ thread_id, seq, note, draft, scene, view }` | `ThreadState` |
| `message_append` | `{ id, thread_id, kind, body, attachment?, status }` | `Message` |
| `note_list` | none | `Note[]` |
| `note_save` | `{ id, topic?, thread_id?, body, base? }` | `Note`. `base` is the text the screen started from: with the sync on, a text that arrived meanwhile stays beside the new one ([sync.md](sync.md)) |
| `note_delete` | `{ note_id, base? }` | null, or the `Note` that is left when a text had arrived that `base` did not show |
| `preferences_get` | none | `{ theme, grid, mode, skills_off, plan_view, locale }` |
| `preferences_update` | `{ theme?, grid?, mode?, skills_off?, plan_view?, locale? }` | `Preferences` |
| `session_begin` | `{ thread_id, session_id, pack_id, pack_rev, task_id, mode, seed? }` | `{ thread_id, view, task }`; selects the session for the thread |
| `session_open` | `{ session_id }` | `{ thread_id, view, task }` |
| `draft_save` | `{ session_id, seq, scene }` | stored `seq` |
| `hint_request` | `{ session_id, client_event }` | core `Help`: `{ level, content, replayed }`. The core decides the level; the same event returns the same record |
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
| `review_queue` | `{ limit?, day_start_utc? }` | stage 04 review queue (docs/learning.md, "Native API") |
| `review_answer` | `{ pack_id, pack_rev, task_id, kind, client_event, answer, evidence? }` | `{ receipt, replayed }` |
| `attempt_submit_with_evidence` | `{ session_id, client_event, answer, evidence? }` | as `attempt_submit` |
| `run_answer_with_evidence` | `{ run_id, answer, evidence? }` | `RunStatus` |
| `calibration` | none | `TopicCalibration[]` |
| `knowledge_map` | `{ pack_id, pack_rev }` | `KnowledgeMap` |
| `plan_graph` | `{ done? }` | `PlanGraph` |
| `mixed_check_start` | `{ run_id, thread_id?, kind, packs, per_pack?, seed? }` | `RunStatus` |
| `lab_pack` | none | `PackSummary` of the solids lab |
| `lab_reading` | `{ shape, radius_cm, height_cm, slice_percent }` | `{ measurements, table }` |
| `chat_send` | `ChatRequest` (docs/tutor.md, Free chat), `onEvent` | `{ route: "needs_consent", preview, network }`, `{ route: "unavailable", code }` or `{ route: "finished", code, messages, stored }` |
| `chat_approve_and_send` | `{ request_id, digest }`, `onEvent` | as `chat_send` |
| `chat_cancel` | `{ request_id }` | null |
| `practice_from_thread` | `{ request_id, thread_id, count }` | `{ route, ... }` (docs/tutor.md, Check understanding) |
| `practice_grade_rubric` | `{ request_id, thread_id, prompt, key_points, learner_answer }` | the same routes |
| `practice_approve` | `{ request_id, digest }` | `{ route: "finished", code, value }` |
| `practice_begin` | `{ thread_id, session_id, pack_id, pack_rev, task_id }` | the opened session |
| `tutor_program_pick` | none | `{ path }` or null |
| `open_link` | `{ url }` | null |
| `tutor_config_get` | none | `TutorConfig { providers, slots, keyring, kinds, price_table_date }` |
| `tutor_provider_save` | `{ id, kind, label, endpoint, model }` | `ProviderView` (`openai_compatible` and `open_ai_compatible` both accepted; a change of kind or endpoint origin forgets the profile's key) |
| `tutor_provider_remove` | `{ id }` | null (also drops its key and slot bindings) |
| `tutor_key_set` | `{ id, key }` | `ProviderView` (key in memory, and in the OS keyring when enabled; never echoed, logged or stored in SQLite) |
| `tutor_key_clear` | `{ id }` | `ProviderView` |
| `tutor_keyring_set` | `{ enabled, consent }` (`consent: true` needed to enable) | `KeyringView { available, enabled }` |
| `tutor_slots_set` | `{ strong?, cheap?, vision? }` (absent keeps, null unbinds) | `SlotsView` |
| `tutor_test` | `{ id }` | `{ code, models? }` (no learner text sent) |
| `tutor_skills_get` | none | `SkillInfo[]` (20 skills; check, output and payload keys are read-only) |
| `tutor_instruction_set` | `{ skill, text }` (`text: null` resets) | `SkillInfo` |
| `tutor_ask` | `{ request_id, skill, thread_id?, session_id?, learner_text }` | `{ route: "local", skill, output }` or `{ route: "consent", preview, network }` or `{ route: "unavailable", code }` |
| `tutor_run` | `{ request_id, digest }` + `onEvent` channel | `{ outcome, record, session }`; streams `TutorEvent`s |
| `tutor_cancel` | `{ request_id }` | null (cancels a run or drops a prepared request) |
| `tutor_meter_get` | none | `{ session, all_time, recent, price_table_date }` |
| `draft_ask` | `{ request_id, topic, goal?, level?, source? }` | `AskReply` (consent or unavailable) |
| `draft_run` | `{ request_id, digest }` + `onEvent` channel | `DraftSummary`; streams `DraftEvent`s; the accepted pack is held until saved or discarded |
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
(to `tutor-ask-hint` when enabled, then to `consent-allow`) and reports progress in the
document title (`smoke-tutor focus=hint`, `smoke-tutor focus=allow`, finally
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
  `endpoint`) and a stored path is never spawned: the program resolved now is used, and
  the consent preview shows it. No program in `PATH`: `cli_not_installed`. The one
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

