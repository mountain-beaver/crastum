# Export schema

Stage 03. The JSON backup written by `backup_export` and read by `backup_preview` /
`backup_restore` ([storage.md](storage.md)), and the Markdown export of one thread. The
Rust definition is `crates/store/src/export.rs` (`ExportFile`, `ExportData`); every object
refuses unknown fields.

## Format

One UTF-8 JSON object, at most 96 MiB, 6,000,000 values (list items, object members,
lists and objects), 1,000,000 objects and nesting depth 32 (the writer refuses to produce a
file past any of these, so every export can be restored; builds before the 96 MiB limit
refuse a file over 32 MiB). Plan node titles follow the
title rule (at most 200 characters, no control characters) and a node lists at most 200
prerequisites:

| Field | Type | Meaning |
|---|---|---|
| `format` | string | Always `"atlas-export"`. Anything else is `not_backup`. |
| `version` | integer | Export format version, `4` in this build (versions 1 to 3 are read). |
| `schema` | integer | Store schema the backup was written from (`7`). |
| `exported_utc` | integer | Export time, UTC milliseconds. |
| `digest` | string | SHA-256 (lowercase hex) of the compact JSON of `data` as Atlas serialises it (field order of the Rust structs). Key order and whitespace in the file do not matter: the reader re-serialises `data` before checking. A mismatch is `not_backup`. |
| `data` | object | The learner's data, below. |

`data`:

| Field | Content |
|---|---|
| `threads` | `{ id, subject, title, kind: "lesson"\|"own", topic, created_utc, updated_utc, archived, pinned?, chat_mode? }` (version 4: `pinned` is left out while false, `chat_mode` while `explain`) |
| `thread_states` | `{ thread_id, session_id, note, draft, scene, view, seq, updated_utc }`: private note, unsent draft, scene and view JSON |
| `messages` | `{ id, thread_id, ordinal, kind: "learner"\|"tutor"\|"system", body, attachment, status: "complete"\|"interrupted", attempt_id, created_utc }` |
| `notes` | Library notes `{ id, topic, thread_id, body, updated_utc }` |
| `packs` | `{ id, rev, digest, body }`: only packs referenced by `sessions`, `assessment_runs` (a mixed check names a pack per item) and `review_answers`, `body` is the canonical pack JSON |
| `sessions` | `{ thread_id, started_utc, snapshot }`: the core `Session` snapshot; attempts, hints and the draft live inside it |
| `assessment_runs` | `{ thread_id, pack: [id, rev] \| null, session_id, updated_utc, snapshot }`: the core `AssessmentRun` snapshot, finished or interrupted; `session_id` (optional, default `null`) links a run to a learning session |
| `reviews` | `{ skill, due_utc, memory, last_attempt }`: review memory per skill |
| `plan` | The core plan book `{ "revisions": [...], "active": n \| null }` |
| `ui_state` | Version 3 (stage MVP): `{ key: value }`, the screens' own state (storage.md, table `ui_state`): the Studio's conversation, notes and workout sessions. Omitted when empty. Replace writes it as given; merge adds keys this store does not have. |
| `kept_attempts` | Version 4 (MVP v2): `{ id, pack: [id, rev], task, mode, answer, correct, hints, submitted_utc }`, attempts whose thread was deleted while a review card still names them in `last_attempt`. Omitted when empty |
| `preferences` | `{ theme, grid, mode, skills_off, plan_view?, locale? }` (`plan_view`: `list` or `graph`, stage 04; `locale`: `auto`, `en` or `ru`, version 4; both left out when unset. Any other interface language is a choice of the device and never written here: older builds refuse the file otherwise); `null` means "not set" (the default applies) |

Never included: credentials or tutor keys (D-32), file paths, the database's internal row
IDs, safety copies.

On import every record is validated again: limits and IDs as for a normal write, snapshots
through the core (a session snapshot must verify against its pack), references through
SQLite's foreign keys, attempts re-derived from the session snapshots (so they cannot
disagree with them), message ordinals numbered 1, 2, 3, ... per thread. A lesson thread
without a topic is accepted (threads migrated from schema 2 have none); a new one
created in the app must name its topic. Pack rules (built-in `atlas.*` packs are authoritative) are in
[storage.md](storage.md#restore).

## Versioning

- `version` changes only when an older reader would misread a file. A reader refuses a
  newer `version` with `unsupported_version` (`detail`: `{"error": "newer_backup",
  "found", "supported"}`) before parsing `data`, and likewise a `schema` newer than its
  own store schema.
- Adding a field is a version change too (objects refuse unknown fields), so an old
  build never silently drops data from a newer backup.
- Older versions stay readable. Stage 04 writes version 2 and reads versions 1 and 2.
  Version 2 adds two lists to `data`, both omitted when empty: `review_answers`
  (`{client_event, pack: [id, rev], task, kind, answer, grade, due_utc, submitted_utc}`,
  re-graded by the core on restore; the grade must fit the answer) and `evidence`
  (`{attempt_id? | run_id? + item?, topic, reasoning?, confidence?, recorded_utc}`,
  validated by the core and checked against its attempt or answered run item). A
  version 1 file has neither, so it digest-checks and restores unchanged
  (`crates/store/tests/fixtures/backup-v1.json`, written by the stage 03 build, is
  restored by `crates/store/tests/study.rs`). Mixed checks bring every pack their items
  name. A merge adds review answers whose event is new and evidence whose answer exists
  after the merge.
- Version 3 (stage MVP) adds `ui_state`, omitted when empty, so a version 1 or 2 file
  restores unchanged and a version 3 file without screens' state reads the same as version 2.
- Version 4 (MVP v2) adds `pinned` and `chat_mode` to a thread, `locale` to the preferences
  and `kept_attempts`. Each is left out at its default, so a version 1 to 3 file
  digest-checks and restores unchanged.
- Version 7 (schema 12, D-135) adds `task_marks` (`{skill, withdrawn, reason, updated_utc}`) and the answer `{"kind": "unknown"}` in
  `review_answers`. It is written only when one of them is there; any other file keeps the number and the bytes it had.
- The store schema (`schema`) and the export `version` are independent: a migration that
  does not change the exported shape keeps `version`.

## Example

A backup with one own topic, its working state, one message, one library note and a
light theme. `store_inspect --check-export` validates a file.

```json
{
  "data": {
    "assessment_runs": [],
    "messages": [
      {
        "attachment": null,
        "attempt_id": null,
        "body": "Why is 0! equal to 1?",
        "created_utc": 1797411780000,
        "id": "m-1",
        "kind": "learner",
        "ordinal": 1,
        "status": "complete",
        "thread_id": "t-own-1"
      }
    ],
    "notes": [
      {
        "body": "n! counts orderings; there is one ordering of nothing.",
        "id": "n-1",
        "thread_id": null,
        "topic": "factorial",
        "updated_utc": 1797411840000
      }
    ],
    "packs": [],
    "plan": {
      "active": null,
      "revisions": []
    },
    "preferences": {
      "grid": null,
      "mode": null,
      "skills_off": null,
      "theme": "light"
    },
    "reviews": [],
    "sessions": [],
    "thread_states": [
      {
        "draft": "and 0^0?",
        "note": "empty product",
        "scene": {},
        "seq": 1,
        "session_id": null,
        "thread_id": "t-own-1",
        "updated_utc": 1797411720000,
        "view": {
          "route": "lesson"
        }
      }
    ],
    "threads": [
      {
        "archived": false,
        "created_utc": 1797411660000,
        "id": "t-own-1",
        "kind": "own",
        "subject": "math",
        "title": "Why is 0! equal to 1?",
        "topic": null,
        "updated_utc": 1797411780000
      }
    ]
  },
  "digest": "30e0db341b8585b84fef853e50e27e019674f195786fc6da36bc682ab7580f78",
  "exported_utc": 1797411960000,
  "format": "atlas-export",
  "schema": 3,
  "version": 1
}
```

## Markdown

`thread_export_markdown` writes one thread for reading outside Atlas (D-61 research row).
It is not a backup and cannot be restored.

```text
# <title>

- Subject: <subject>
- Started: 2026-12-16 09:01 UTC
- Last activity: ...
- Exported: ...

## Private note        (if any, as Markdown)
## Unsent draft        (if any)
## Conversation        "**Learner** · <time>", "**Tutor** (interrupted) · <time>", then the text:
                       the learner's in a fenced block, a reply as Markdown with
                       "[Drawing: <title>]" where a drawing stood and without colour marks
## Attempts            (if the thread has sessions) one "### Task ..." part per session,
                       oldest first: task, pack, revision, mode, then a table:
                       # · time · answer · result · hints before
```

Rules:

- Title and subject are escaped for inline Markdown and HTML (`&`, `<`, `>` as entities;
  `\ ` `` ` `` `[ ] ! * _ | #` backslash-escaped; line breaks become spaces), so they render as
  the literal text.
- Notes, drafts and messages are put in a fenced code block (`` ```text ``) whose fence
  is longer than any backtick run inside; `\r\n` and `\r` become `\n`. Nothing the learner
  or a tutor wrote can become a heading, link, image or HTML.
- Exam correctness is withheld exactly as in the app: an attempt in a run whose feedback
  comes after the finish shows "recorded (shown after the run)".
- Times are UTC, `YYYY-MM-DD HH:MM UTC`.
