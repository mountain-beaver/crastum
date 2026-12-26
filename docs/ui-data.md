# UI data: the content port and its two adapters

Stage 02. Every screen reads and writes the learner's data through one interface, the
content port (`ui/src/lib/bridge/port.ts`). Two adapters implement it: the native one
calls the desktop host's commands, the web one runs the core in WebAssembly and keeps the
data in browser storage. Screens never grade, never touch storage and never know which
adapter they run on; they read through `content` (`ui/src/lib/bridge/content.ts`) and the
data store `data` (`ui/src/lib/data/app.svelte.ts`).

## Port

`ContentPort` has one method per store command of [storage.md](storage.md#commands), with
the same snake_case request and reply shapes (`ui/src/lib/bridge/wire.ts`), plus
`packList`. Every method returns a promise; a refusal is a `PortError` with the store's
`code`, `retryable`, `detail` and, for an unreadable expression, `answer`
(`ExpressionDetail`). `toPortError` turns anything else a host throws into `internal`.

`connectPort()` (`ui/src/lib/bridge/index.ts`) picks the adapter the build was made for
(`$host-bridge`: `web.ts` or `desktop.ts`) and refuses a mismatch (`bridge_missing`,
`wrong_build`), so a desktop build never falls back to browser storage and the web demo
never calls Tauri.

`data` loads once at start (`data.start()`): packs, threads, the built-in lesson threads
with their receipts, notes, preferences, the plan book and open assessment runs. Screens
derive everything else from it: a topic's evidence is counted from the receipts the core
issued (`content.topicEvidence`), a thread's time from the store's `updated_utc`.

| Learner record | Port calls | Identifier |
|---|---|---|
| Lesson thread of a built-in topic | `threadCreate` (kind `lesson`), `threadOpen` | `t-<topic>` |
| Own topic (D-68 "My topics") | `threadCreate` (kind `own`, subject `mine`) | `u-<base36 time>` |
| Task session | `sessionBegin`, `sessionOpen` | `s-<topic>.<task>.<mode>` |
| Answer | `attemptSubmit` (receipt kept as a system message) | client event `e-` + 24 hex |
| Hint | `hintRequest` (the core gives the next level; shown while a level below the solution is left) | in the session; client event `e-` + 24 hex |
| Scene, composer draft, solo mode view | `threadStateSave` (`seq` grows) | per thread |
| Note | `noteSave`, `noteDelete` (empty text) | `n-<thread id>` |
| Check, placement, exam, review | `runStart`, `runPendingSave`, `runAnswer`, `runFinish` | `r-<topic>-<base36 time>` |
| Interrupted exam | `runsOpen` (resume), discard recorded in the thread's view | run id |
| Plan | `planPropose`, `planProposePlacement`, `planApply`, `planUndo`, `planGet` | revision |
| Preferences (theme, grid, mode, skills) | `preferencesGet`, `preferencesUpdate` | |
| Backup | `backupExport`, `backupPreview`, `backupRestore`, `backupDiscard` | staged token |

## Native adapter

`createNativePort(invoke)` (`ui/src/lib/bridge/native.ts`) maps each method to one Tauri
command of `desktop/src/commands.rs`: `invoke(name, { request })`, or `invoke(name)` for
the commands without a request (`store_status`, `note_list`, `preferences_get`,
`plan_get`, `plan_undo`, `runs_open`, `pack_list`, `backup_export`, `backup_preview`,
`backup_discard`). The host validates every request again, grades through atlas-core and
writes SQLite; the adapter only names commands and normalizes errors. `backupPreview`
ignores its argument: the host opens the file dialog, so the page never sees a path.
`invoke` is injected, so `native.test.ts` checks command names, argument shapes and the
error mapping without Tauri.

## Web adapter

`createWebPort({ core, storage })` (`ui/src/lib/bridge/webstore.ts`) is the offline web
demo. `core` is the atlas-web module (`ui/src/lib/wasm/pkg`, bindings in
[core.md](core.md#how-the-web-demo-calls-the-core-stage-02)); every grading, hint,
assessment and plan transition is a binding call over a stored snapshot. No request
leaves the page (the gate's offline step checks the bundle and every screen).

- Storage: one `localStorage` key, `atlas.store`, holding
  `{ format: "atlas-web-store", version: 3, data_rev, last_saved_utc, threads, states,
  messages, notes, sessions, runs, plan, preferences, reviews, review_answers, evidence }`
  (version 1 is upgraded, see "Stage 04"). The record shapes are the
  store's (`ThreadSummary`, `ThreadState`, `Message`, `Note`), so a screen cannot tell the
  adapters apart.
- Every write applies the change to a copy, checks the whole copy with the start-up rules
  (`validateData`), persists it, and only then makes it current: a refused or failed write
  changes nothing. `QuotaExceededError` is `storage_full`; any other storage failure is
  `write_failed` (both retryable).
- Start-up: data from a newer version is left untouched and every call is refused with
  `unsupported_version`; data that fails validation is moved to `atlas.store.damaged`,
  the demo starts empty and a toast says so (`corrupt`).
- Validation (`validateData`): exact fields (unknown ones refused), the write-path rules
  for identifiers, titles, texts and JSON sizes, enum values (thread kind, message kind
  and status, run kind, preferences), references (a state's session belongs to its own
  thread, every message, run and note names a thread), and the core for everything it
  owns: each session and run snapshot must open (`sessionOpen`, `runStatus`) and match its
  record, the plan book must pass `planCheck`, and each stored receipt must equal the
  receipt the core re-derives from its session (`sessionReceipts`). Core checks are
  cached by snapshot text.
- Session-only: when `localStorage` is unavailable (private mode, blocked storage) the
  adapter keeps the same data in memory for the tab and an alert says the work lasts
  until the tab is closed (`error.store.sessionOnly`). This is the only case without
  persistence.
- Backups: `backupExport` downloads `{ format: "atlas-web-backup", version: 3,
  exported_utc, data }`. `backupPreview({ text, bytes })` refuses more than 32 MiB
  (`not_backup`; this is the web demo's own limit, the desktop app takes 96 MiB), a newer version (`unsupported_version`) and any file that fails
  validation (`not_backup`), then shows current, incoming and merge counts.
  `backupRestore` keeps, merges or replaces. A merge adds whole threads only: a thread
  whose id, session, message or run id is already used is kept out and listed as a
  conflict, with its notes; the merged result is validated before it is stored.
- Markdown export of a thread is native only (`unavailable` in the web demo).

## Stage 04

The port gains the learning loop (docs/learning.md): `reviewQueue`, `reviewAnswer`,
`calibration`, `knowledgeMap`, `planGraph`, `mixedCheckStart`, `labPack`, `labReading`;
`attemptSubmit` and `runAnswer` take an optional `evidence` (`hasEvidence` decides).

- Native: `review_queue`, `review_answer`, `calibration`, `knowledge_map`, `plan_graph`,
  `mixed_check_start`, `lab_pack`, `lab_reading`; an answer with evidence goes to
  `attempt_submit_with_evidence` or `run_answer_with_evidence`, one without to the stage 02
  commands.
- Web: the store is version 3 (MVP v2: `pinned` and `chat_mode` of a thread; version 1 and 2
  data and backups are read and upgraded). Besides the records above it keeps `reviews`,
  `review_answers` and `evidence` in the export v2 shapes (docs/learning.md, "Web store").
  Version 1 data is upgraded on load and on restore: review memory is rebuilt from the
  sessions (`sessionReview`, oldest first), the other two start empty. Each answer stores
  its evidence (`attempt:<id>`, `run:<id>:<item>`) and the new review memory. A review
  answer is idempotent by `client_event`: the same answer and evidence replay the stored
  receipt, anything else is `conflict`. The lab pack comes from `labPack` and is validated
  with the built-ins. Backups are version 3; a merge adds review answers by event, review
  memory for skills not yet known and evidence whose answer exists. Evidence on a review
  answer both sides hold is taken only from an identical answer; another answer under the
  same event keeps the local record and is listed in `conflicts.review_answers`, evidence of
  one answer with other values in `conflicts.evidence`. Review answers count as attempts in
  the inventory. A restored run item's evidence must name an answered item, its topic is
  bounded text, the backup version is 1, 2 or 3, and `__proto__` is not an identifier.
- Retention: the native store keeps every answer and evidence record; the web demo keeps
  them in one `localStorage` key (about 5 MiB per origin), so its history ends where the
  browser's quota ends: the write that does not fit fails with `storage_full` and changes
  nothing, and a backup or the desktop app holds the rest. The atlas-web history bindings
  (`reviewQueue`, `knowledgeMap`, `calibration`) take at most 100,000 snapshots or records
  per request (`MAX_HISTORY_ITEMS`, a resource guard far above what `localStorage` can
  hold, besides the 32 MiB request limit), so the web store never refuses an answer
  because of the number of earlier answers.
- Preferences: `plan_view` (`list` | `graph`) and `locale` (`auto` | `en` | `ru` | `de` | `es` | `pt-BR`), both adapters. The last three
  belong to the device: the web store keeps them under `localStorage['atlas.language']`, not in
  `atlas.store`, because older builds set the whole store aside over an unknown `locale`; native,
  see `interface_language` in docs/storage.md. Backups never hold them.
- Threads (MVP v2): `threadDelete`, `threadPin` and `threadSetMode`, both adapters, with the
  same rules (docs/storage.md, Deleting a thread). The list has pinned threads first.

## Subjects, folders and goals

The wire contract is `ui/src/lib/bridge/places.ts` (D-118). The rules are in atlas-core, once for the app and the web demo:
`places` (subjects, bounds, test dates), `firm` (firmness), `goals` (route), `offer` (when a card is offered), `board` (all of it
together). The store keeps the rows (docs/storage.md).

- Topics: `thread_list`, `thread_open` (`thread`) and every command that changes a topic answer with a `ThreadRow`: `id`,
  `subject` (one of the nine, or null until someone chose one), `folder_id`, `placed` (the learner chose the place), `search_words`, `title`, `kind`, `topic`,
  `created_utc`, `updated_utc`, `archived`, `pinned`, `chat_mode`. The place comes from the learner's choice, else from the model's
  name, else from the built-in topic. A folder decides the subject.
- Ready lessons (kind `lesson`) take a place like own topics, in both adapters: `thread_place` moves where the lesson is listed and what
  its skills belong to, never its name, answers or thread. Unplaced, a lesson has the subject of its pack and is listed only among the
  ready lessons; placed, it is also in its folder or under its subject. The web store has no `placed`: there a thread has `folder_id`
  only once a place was chosen (`isPlaced` in `ui/src/lib/data/places.svelte.ts` reads both). The interface offers only the move.
- `review_queue` takes `scope` (`{kind: "subject", subject}` or `{kind: "folder", folder_id}`) and `ahead`. Every count follows the
  scope; a folder that is not there is `not_found`. Of the skills of one topic due since the same moment the one answered longest ago
  comes first, so what the daily limit held back today is first tomorrow. With `ahead: true` it returns what the queue of the day does
  not: first the due skills its limit held back, then those not due yet, each of the two the weakest first (firmness, then the chance to
  be remembered), `reason` `"ahead"`. The items of the queue of the day are not in it. What was answered today and is not due again is
  left out, and `limit` counts only the items of this queue. The answer goes to `review_answer` as usual: FSRS sees the real time since the last answer, so an
  early answer lengthens the interval by less, never by more.
- Test date: with a `test_date` no skill of the folder is offered later than the start of the day before the test, in the learner's
  calendar (`day_start_utc`; days of 23 and 25 hours included). On that day everything not answered right today is due now. On the day of
  the test the same, except what was answered right on that day or the day before (counted as 24 hours): the test asks for it no more,
  only its own due time does. A folder with more skills than the daily limit is not opened earlier: the rest comes on the day of the
  test, or at once with `ahead`. After the test day the date says nothing. It is computed when the queue is read: a stored card never changes, so another date or
  none restores the usual dates. `SkillRow.due_utc` is the bounded date; `SkillRow.ready` says that a skill can be practised today, due or with `ahead`.
- Firmness: 0 new, 1 slips (the last answer was wrong, or the solution was opened), 2 settling, 3 holds (right answers on two local days
  or more, the last one right and at least 12 hours after the first), 4 holds firmly (3 and an interval of 14 days or more). A right answer after help is settling.
- Goals: a step is `settled` when it is `known` or when every skill answered in its topic holds; `review` when one of them is due; `next`
  is one step at most and goes before the other states; `learning` when its topic is open; else `planned`. `reason`: `gap` (a free step
  with a wrong last answer), `prerequisite` (a free step that something begun builds on), `order` (the first free step). A step whose
  topic is open and whose skills were all answered, none of them wrong last and none due, has passed for now: its state stays `learning`,
  but what builds on it is free, and it is never `next`. When every step is settled or has passed, no step is `next` and `reason` is null.
- atlas-web: `reviewQueue` also takes `threads` (`{id, kind, topic, subject, folder_id}`), `folders`, `scope` and `ahead`;
  `skillList` and `goalView` take `{reviews, sessions, review_answers, runs, packs?, threads, folders, day_start_utc, now}`, `goalView`
  also `goals` as stored, and answers `Goal[]` in the same order; `goalCheck` (a draft) and `folderCheck` (`{name, subject,
  test_date}`) answer null or the refusal `goal_save` and `folder_save` would give.

Since D-135 the same port has `taskWithdraw`, `taskRestore`, `withdrawnList` and `threadAsideGet` / `threadAsidePut`. The web demo keeps
marks in the store (version 6, `webstore-marks.ts`) and asides under a key of their own, `atlas.aside` (`webstore-aside.ts`): no backup
holds them and a damaged value reads as none.

## Tutor port

`ui/src/lib/bridge/tutor.ts` defines `TutorPort` next to the data port: provider settings, keys, keyring, slots, test, skills and instructions, `ask`/`run`/`cancel`, the meter, drafts, generated packs and `pdfImport`. Two adapters:

- A provider profile (`ProviderView`) carries `needs_key`: the host's answer for this very address (docs/tutor.md, `missing_key`), so a server on this computer or in the home network needs none. The page never works it out from the kind; `KindInfo.needs_key` only says what the form asks for a new profile.
- `tutor-native.ts` calls the host commands; `run` and `draftRun` pass a Tauri `Channel` as `onEvent`. The screens match events to their request ID with `EventGate` (tutor.ts), so a late event of a cancelled request is dropped.
- Free chat (MVP v2): `chatSend` and `chatCancel`, wire types in `ui/src/lib/bridge/chat.ts` (docs/tutor.md, Free chat). The events carry no request ID: each call has its own `onEvent`. The web demo answers `chatSend` with `{route: "unavailable", code: "needs_model"}`.
- `tutor-web.ts` (web demo) answers with the deterministic local tutor in WASM (`tutorLocal`, `tutorSkills` in atlas-web); every model feature returns `unavailable` with reason `needs_model`, and the screens say in one line that models work in the desktop app.

A refusal is a `PortError`; `reasonOf` reads `detail.reason` (else the error code) and `reasonLine` maps it to `t('tutor.reason.<code>')` (docs/tutor.md, Reason codes and Host reason codes).

## Fixture host

The browser suite drives the desktop bundle without a native window: `desktop/examples/fixture_host.rs` runs the real host command functions on a disposable store and serves the bundle on loopback (docs/storage.md, Tutor keys and the fixture host). `ui/tests/tutor/ipc_shim.js` gives the page `window.__TAURI_INTERNALS__` (invoke over `fetch`, channels from the NDJSON event lines), so only the transport differs from the app. Models are `ui/tests/tutor/fixture_model.py`, a loopback OpenAI-compatible server with scripted replies (never the network).

## Errors

`errorMessage(e)` (`ui/src/lib/data/errors.ts`) maps every code of
[storage.md](storage.md#failures) to a title and a body from the i18n catalog
(`error.store.<code>.title` and `.body` in `ui/src/lib/i18n/en/common.ts`); an unknown
code falls back to `internal`. Toasts use `errorLine` (title, then what to do); forms show
the body next to the control. The gate checks that every code of the Failures table has
both strings.

| Code | Learner title |
|---|---|
| `unsupported_version` | Saved by a newer Atlas |
| `not_backup` | Not an Atlas backup |
| `too_large` | Backup too large |
| `invalid` | Not saved |
| `not_found` | Not found |
| `conflict` | Changed elsewhere |
| `stale` | A newer version is saved |
| `storage_full` | Storage is full |
| `read_only` | Cannot write here |
| `busy` | Data is busy |
| `corrupt` | Saved data is damaged |
| `write_failed` | Could not save |
| `unavailable` | Data unavailable |
| `session` | Answer not accepted |
| `assessment` | Check answer not accepted |
| `plan` | Plan not changed |
| `pack` | Lesson unavailable |
| `file_failed` | File not read or written |
| `internal` | Something went wrong |

An expression the core cannot read comes with `answer: { code, at?, token? }`
(`ExpressionDetail`, U3 of review 01b). `expressionMessage` turns it into
`error.expression.<code>` plus "Check character n" (`n = at + 1`); the answer field is
marked invalid and nothing counts as an attempt.

Answers the UI cannot build at all (an empty field, text that is not a number, no choice)
are caught before any call (`buildAnswer` in `ui/src/lib/data/answer.ts`) with
`error.answer.*`. This only checks the form of the answer, never its correctness.

## Idempotent submit

A lesson answer gets its client event id once per submission (`SubmitGate` in
`ui/src/lib/data/submit.ts`, `newEventId`: `e-` and 24 random hex digits):

- while a submission is on its way, a second Check (a double click, Enter twice) sends
  nothing;
- after an error the event id is kept, so pressing Check again with the same answer sends
  the same event, and the store replays the first attempt if it was written before the
  reply was lost (the attempt id is derived from the session and the event in both hosts);
- a changed answer, a new task or a new session gets a new event id;
- once graded, the same unchanged answer is not sent again (a double click whose second
  click arrives after the reply, acceptance 02-3): the lesson says "Same answer as before",
  the review and the lab keep the verdict on screen. The check compares the answer alone,
  since evidence clears after a verdict. A changed answer, a new task or session, new lab
  numbers or a reset allow the next submission; a reply that returns after a reset marks
  nothing (`SubmitGate` epoch).

Assessment answers have no event id in the core; the practice store sends one answer at a
time and, after an error, asks `runStatus` whether the cursor moved before offering a
retry, so an answer is never recorded twice. Tests: `ui/src/lib/bridge/native.test.ts`
and `webstore.test.ts` (`idempotent`), `ui/tests/core/test_flows.py`
(`test_double_click_and_retry_record_one_attempt`), and the replay tests of `crates/web`.

## Persistence

| What | Native app | Web demo |
|---|---|---|
| Threads, own topics, receipts | SQLite (`threads`, `messages`, `attempts`) | `atlas.store` |
| Scene, composer draft | `thread_state`, saved 400 ms after the last change and on leaving | same |
| Notes | `notes` (Library lists them) | same |
| Plan with undo | plan book revisions; the starting plan becomes revision 1 before the first change | same |
| Preferences | `preferences` (theme also kept locally for the first paint) | same |
| Interrupted exams | open runs with the unsent answer; Resume or Discard on Practice | same |
| Imported library texts | local only (`atlas.demo.library.imported`), not in the store backup | same |

A restart reads all of it back (`data.reload`); the browser suite reloads the page and the
native smoke restarts the binary to prove it.

## Demo

Only the tutor's replies are still demo data: the tutor UI wiring is a later stage. The
sidebar says "Demo tutor" in the native app and "Web demo" in the web build
(`data-testid=source-label`). Topic texts, scene ranges and the starting plan come from
`ui/src/lib/demo` (content, not learner data); they carry no answer keys, no wrong-answer
texts and no checker.

## Episode fields of the session view (WP-03b)

`SessionView` carries `phase` (`before_commit`, `open`, `done`), `outcome` (null while the task is open and in an exam), `stuck` and `guiding_turns`. They are read-only facts from the core. No screen acts on them yet: the controls for "I'm stuck", "Stop questions", "Show solution" and leaving a task come with WP-05. After a confirmed solution `can_submit` is false and a submission is refused with reason `episode_done`.
