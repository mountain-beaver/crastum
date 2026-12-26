# Learning loop (stage 04)

Stage 04 closes the learning loop below the UI: spaced review under FSRS, honest evidence
categories, the learner's reasoning and confidence, calibration, a knowledge map, the
plan graph, mixed-topic checks, the solids lab graded in the core, and a repair rule for
repeated misconceptions. Every rule lives in `atlas-core` (pure: no clock, no IO; time
comes in as arguments). The native store (`atlas-store`, `desktop/src/commands_learning.rs`)
and the web bindings (`crates/web/src/learning.rs`) call the same core functions, so both
hosts show the same queue, map and calibration for the same history. Decisions: D-30
(FSRS), D-62 (reasoning and confidence), D-63 (knowledge map).

This page is the contract for the UI agent: the rules first, then the exact API on both
hosts.

## Scheduler

`atlas_core::schedule::Fsrs` implements FSRS-6 (the 21 default weights of FSRS-6,
`FSRS6_DEFAULT_WEIGHTS`, desired retention 0.9, maximum interval 36 500 days) behind the
`ReviewScheduler` trait of `atlas_core::review`. It is our own f64 implementation; the
`fsrs` crate 7.0.0 (BSD-3-Clause) is a dev-dependency only and serves as the reference:
`crates/core/tests/fsrs_reference.rs` checks the default weights, the first review for
every rating, and every rating after a grid of memory states (stability × difficulty ×
elapsed days 0, 1, 2, 3, 7, 30, 100, 365 and 3 000; day 0 is a same-day review) against
the crate's FSRS-6 (`FSRS::new(&FSRS6_DEFAULT_PARAMETERS)`; its `FSRS::default()` is
FSRS-7): stability, difficulty and the rounded interval. The crate
itself cannot be a runtime dependency: its normal tree pulls `rand`, `rayon` and `ndarray`, which
the gate bans from the core.

- A state (`ReviewState`) carries `due_utc`, `reps`, `lapses`, `last_utc`, the scheduler
  (`{name: "fsrs", version: 6, params}`), the FSRS `memory` `{stability, difficulty}`,
  `first_success_utc`, `transfer_utc` and `last_grade`. All new fields are optional, so a
  stage 01–03 state (`fixed_delay`, no memory) still parses and simply starts as a new
  FSRS card at its next review.
- Elapsed time is whole days, `floor((now - last_utc) / 86 400 000)`. A same-day review
  uses the FSRS-6 short-term formula.
- The interval is `round(S / factor · (0.9^(1/decay) - 1))` days, clamped to 1 to 36 500.
  Intervals are never negative and are monotone in the rating (property tests in
  `crates/core/tests/scheduler.rs`).
- The scheduler never reads a clock: `review(previous, grade, now)`.

## Withdrawn tasks and "I don't know" (D-135)

A task the learner took out of the review (`atlas_core::withdrawn`) is in no queue, skill list, map, repair, calibration or mixed check,
and a miss on it is not told to the tutor. Its history stays, and it comes back with the memory it had. A goal step whose topic has no other task left
is settled; a mixed check leaves out a pack without a task left, and a draft lesson's placement asks for the goals that are left. Lesson screens still show it.

`{"kind": "unknown"}` is an answer of the review only. It grades `not_yet` (Again), returns the right answer with `feedback:
{"kind": "not_known"}`, names no misconception and refuses evidence. In a check inside a talk the same button takes the ordinary way
of the worked solution (`solution_offer`, `solution_confirm`). `SkillRow.shaky` is true after `SHAKY_LAPSES` (3) lapses while the skill
does not hold.

## Rating mapping

The scheduler's only input is the honest evidence category (`Grade`, snake_case on the
wire). The mapping to FSRS ratings:

| Grade | Meaning | FSRS rating |
|---|---|---|
| `not_yet` | answered, not solved; or solved only after a wrong pick from a finite set of answers (choice, true/false, multi-select, order), where only the first submission is graded | Again (1) |
| `assisted` | solved after hints or the worked solution | Again (1) |
| `weak_first_try` | solved on the first try by picking (choice, true/false, multi-select, order) | Hard (2) |
| `after_retries` | an open answer (a number, an expression, a scene state) solved without help after more than one attempt | Hard (2) |
| `first_try` | solved on the first attempt without help | Good (3) |
| `delayed_transfer` | solved without help in a delayed transfer, at least 24 h after the first independent success | Easy (4) |

Help never earns more than Again: a hint-assisted success is not memory. A lesson task
moves review memory once, when its last attempt ends the task (correct, or the mode allows
no retry), graded from the session by one rule (`session::classify`, then
`Grade::from_session`). Reasoning and confidence are never inputs. The native store and the
web store both call `history::session_review` for this, so they cannot differ.

A right answer after a wrong pick (`Evidence::Eliminated`) is kept as learning: the task
is solved and both attempts are on record. It is not an independent success: it creates no
card and starts no delayed-transfer clock; a card that already exists takes it as a miss.

## Delayed transfer

An independent success is `after_retries`, `first_try` or `delayed_transfer`. The first
one is stored as `first_success_utc`. A `delayed_transfer` grade counts only when `now` is
at least 24 hours (`TRANSFER_DELAY_MS`) after `first_success_utc`; otherwise it is
downgraded to `first_try` (`review::honest_grade`). The queue offers a skill as a delayed
transfer (kind `delayed_transfer`) once, at `max(first_success_utc + 24 h, due_utc)`, and
only for tasks with a produced answer (never a choice). After a successful transfer
(`transfer_utc` set), the skill returns to ordinary reviews.

## Due queue

`schedule::due_queue(cards, repairs, packs, {now, limit, answered_today, seed})`:

1. Repairs first (oldest first), see the repair rule.
2. Then due items: reviews with `due_utc <= now` and open delayed transfers. Topics
   (packs) are shuffled with the seed (the day number, so the order stays the same all
   day), then the queue takes one item per topic in turn; inside a topic the most overdue
   first.
3. A skill appears once; a repair wins over its due review.
4. Daily limit: `min(limit, 200) - answered_today` items (default limit 20). Repairs count
   against it. Today is the learner's day (`schedule::today`): an answer dated on a later day was
   given under a wrong clock and uses up nothing. `held_back` counts due items left for another day; `next_due_utc` is the
   next due time among the skills not in the queue.

Review answers are graded at once (a review is not an exam) by
`schedule::review_answer`: correct and `kind = delayed_transfer` is `delayed_transfer`
(subject to the 24 h rule), correct by picking is `weak_first_try`, other correct answers
`first_try`, wrong `not_yet`. A delayed transfer of a picking task is refused (`invalid`).
The receipt carries correctness, feedback (never the key), the misconception and its
repair text, the grade, the rating, the next due time and the task's explanation.

## Repair rule

A misconception tag recorded in at least 2 distinct sources of one pack (a source is a
session, `session:<id>`, or a review answer, `review:<event>`; two wrong answers in one
session count once) brings forward a targeted task whose catalogue names that tag. The
target is the first task in pack order of:

1. a task with a produced answer where the tag was not recorded;
2. a task with a produced answer;
3. a picking task where the tag was not recorded;
4. any task naming it.

The repair is resolved, and leaves the queue, once the target has an independent success
after the latest appearance (for a picking target, any unassisted success). A target missed
today, in a lesson or in the review, waits until the next day like any miss (D-113). Repair items
have `reason: "repair"` with the `tag` and `occurrences`. Tests:
`crates/core/tests/scheduler.rs` (`target`), `crates/store/tests/study.rs`
(`a_repeated_misconception_brings_a_repair_forward`), and the web test
`review_answers_queue_and_repairs_follow_the_native_rules`.

## Evidence fields

Every answer (lesson attempt, review answer, assessment item) can carry
`evidence: {reasoning?, confidence?}` (`atlas_core::evidence::AnswerEvidence`, unknown
fields refused):

- `reasoning`: text up to 2 000 characters. The only control character allowed is a line
  break; `\r\n` and `\r` become `\n`; text that is blank after trimming is absent.
- `confidence`: an integer 1 to 5 (1 = guessing, 5 = certain).
- Empty evidence (both absent) is no evidence.

Evidence is stored separately (table `answer_evidence`) and never read by grading: the same
answer with and without evidence yields the same receipt (tested on both hosts). It is
part of a request's identity: a retried event must carry the same evidence, other evidence
under the same event is a `conflict`. Errors: `invalid` with `field: "evidence"` and a
reason (`reasoning is longer than 2000 characters`, `reasoning contains a control
character`, `confidence must be 1 to 5`).

## Calibration

`evidence::calibration(records)` per topic (pack identifier): `answered`, `correct`, the
counts per confidence level (`levels: [{confidence, answered, correct}]` for 1 to 5),
`sure_but_wrong` (confidence 4–5 and wrong), `unsure_but_right` (1–2 and right) and
`mean_confidence`. Records come from every answer with a confidence whose correctness the
learner has seen: lesson attempts outside exams, review answers, and items of finished
runs (an open run or an exam session contributes nothing, so nothing is revealed early).

## Knowledge map

`map::knowledge_map(pack, evidence)` for any pack (built-in, lab or generated): one node
per task, one link per prerequisite (`requires`).

- Node `category` is the strongest evidence on the task: `unknown`, `not_yet`,
  `assisted`, `after_retries`, `first_try`, `delayed_transfer`. A first try by picking
  counts as `first_try` with `weak: true` (a possible guess; the UI should show it as
  weaker) and never outranks `after_retries`. A task whose best evidence is `not_yet`
  but which was solved after a wrong pick has `corrected: true` ("Solved after more than
  one try").
- Also: `goal`, `ready` (every prerequisite has an independent success), `evidence` (how
  many pieces), `last_utc`.
- Layout hint: `layer` is the longest prerequisite chain below the node (topological
  layers, 0 for roots); `order` is the position within the layer in pack order. The
  layout is stable: it depends on the pack only, never on the evidence.
- Links: `{from, to, met}` where `met` means the prerequisite has an independent success.
- `counts` per category, `layers`.

Evidence per task (`history::task_evidence`): lesson sessions (exams left out), review
answers, and finished runs (a correct item of a delayed-transfer run started at least 24 h
after the task's first independent success is `delayed_transfer`).

## Plan graph

`map::plan_graph(content, done)` for the active plan: nodes in plan order with `state`:
`done` (in `done`, or placed by a placement check), `current` (the first node in plan
order whose prerequisites are all done), `next` (other nodes whose prerequisites are all
done), `locked` (the rest). Each node has `title`, `minutes`, `placed`, `layer`, `order`
and `position` (study order). Links `{from, to, met}`; `current` names the current node.
The plan book does not record completion: the UI passes the nodes it knows are done.

## Mixed checks

`AssessmentRun::start_mixed(id, kind, groups, per_pack, seed, now)` mixes items from 1 to
20 packs (each once) with the exam rules of every run (help locked, nothing revealed
until finished, score and explanations after). Each pack's items are shuffled with the
seed and cut to `per_pack`; the packs are shuffled; the run takes one item per pack in
turn. Every item carries `source: {pack, rev}` (in `ItemView` and `ItemResult`). A delayed
transfer leaves out picking items (`assessment::mixed_items`). A mixed run then goes
through the ordinary run commands (answer, pending input, finish).

## Solids lab

The lab is a pack, `atlas.solids` rev 1 (`packs/lab/solids.json`, compiled into the core
as `lab::SOLIDS_PACK`), with a new scene type `solid` (docs/packs.md): shape cylinder or
cone, radius 1–5 cm, height 2–9 cm and a table of slice area by height, recomputed by the
validator. Its tasks (cylinder volume, the cone prediction, cone volume, a slice area, the
cone formula) are graded by the core with misconceptions (`cone-half-cylinder`,
`cone-as-cylinder`, `area-scales-linearly`, `radius-not-squared`). The prediction that
stage 02 graded in the UI is the task `predict-cone`: start a session on it
(`session_begin` with `atlas.solids`, rev 1) and submit `{kind: "choice", key}`.
`lab::reading(controls)` gives the live measurements (`volume_in_pi_cm3`,
`slice_radius_cm`, `slice_area_in_pi_cm2`) and the non-visual table (slice area at 0, 25,
50, 75, 100 % and at the current height). The native host registers the lab pack with the
built-ins; neither `pack_list` nor `packCatalog` lists it (they keep the seven topics).

## Native API

Commands in `desktop/src/commands_learning.rs`, called as `invoke(name, { request })`.
Requests are snake_case, unknown fields refused; times are set by the host. Errors are
the usual `CommandError` (docs/storage.md, "Failures").

| Command | `request` | Returns |
|---|---|---|
| `review_queue` | `{ limit?, day_start_utc? }` (`day_start_utc`: the learner's local midnight in UTC ms, at most 26 hours before now, so a 25-hour day around a clock change works) | `{ items: [{ pack, task, kind, reason, tag?, occurrences?, due_utc, pack_rev, pack_title, task_view }], remaining_today, held_back, answered_today, limit, next_due_utc }` |
| `review_answer` | `{ pack_id, pack_rev, task_id, kind: "review"\|"delayed_transfer", client_event, answer, evidence? }` | `{ receipt: { pack, rev, task, kind, correct, feedback, misconception, grade, rating, due_utc, explanation }, replayed }` |
| `attempt_submit_with_evidence` | `{ session_id, client_event, answer, evidence? }` | as `attempt_submit`: `{ receipt, replayed, next }` |
| `run_answer_with_evidence` | `{ run_id, answer, evidence? }` | `RunStatus` |
| `calibration` | none | `TopicCalibration[]` |
| `knowledge_map` | `{ pack_id, pack_rev }` (any stored pack: built-in, lab or generated) | `KnowledgeMap` |
| `plan_graph` | `{ done?: NodeId[] }` | `PlanGraph`; `not_found` without an active plan |
| `mixed_check_start` | `{ run_id, thread_id?, kind, packs: [{ pack_id, pack_rev }], per_pack?, seed? }` | `RunStatus` (the same request again returns the run; another request under the same `run_id` is a `conflict`) |
| `lab_pack` | none | key-free `PackSummary` of `atlas.solids` |
| `lab_reading` | `{ shape: "cylinder"\|"cone", radius_cm, height_cm, slice_percent }` | `{ measurements, table }`; `invalid` naming the control out of range |

Idempotency follows stage 03: a retried `client_event` with the same request replays the
stored receipt (`replayed: true`, nothing written); another request under it is a
`conflict`. `client_event` values must be unique per device across lesson submissions
(`submission.client_event` is unique); review answers have their own namespace.

## Web API

Bindings in `crates/web/src/learning.rs`, exported by `atlas-web` (JSON string in,
`{"ok": …}` or `{"err": WebError}` out, as every binding). The web store keeps the history
and passes what each call needs.

| Binding | Request | Reply |
|---|---|---|
| `evidenceCheck` | `{ evidence }` | the stored form, or `null` when empty |
| `attemptSubmit` (extended) | adds `evidence?` and `recorded_evidence?` (what the store holds for this attempt, so a retry is checked) | adds `evidence?`: the `EvidenceRecord` to store (absent on a replay) |
| `runAnswer` (extended) | adds `evidence?`, `pack_id?` (the run's pack, the topic of a single-pack run), `now?` | adds `evidence?`: the `EvidenceRecord` to store |
| `sessionReview` | `{ snapshot, state? }` after a submission that was not a replay | `{ skill, state }`; store `state` under `skill` unless it is `null` |
| `scheduleNext` | `{ state?, grade, now }` | the next `ReviewState` |
| `reviewQueue` | `{ reviews: [{ skill, memory }], sessions: [snapshot], review_answers: [ReviewAnswerRecord], packs?: [generated pack text], limit?, day_start_utc?, now }` | the same shape as native `review_queue` |
| `reviewAnswer` | `{ pack_id, pack_rev, pack?, task_id, kind, client_event, answer, evidence?, state?, recorded?: { record, evidence? }, now }` | `{ receipt, replayed, skill, state, record, evidence }`: store `record` under `client_event`, `state` under `skill`, `evidence` if present |
| `knowledgeMap` | `{ pack_id, pack_rev }` or `{ pack: text }`, plus `sessions`, `review_answers`, `runs: [{ snapshot, pack_id? }]`, `packs?` | `KnowledgeMap` |
| `calibration` | `{ evidence: [EvidenceRecord], sessions, review_answers, runs, packs? }` | `TopicCalibration[]` |
| `planGraph` | `{ book, done? }` | `PlanGraph`; `not_found` without an active plan |
| `mixedCheckStart` | `{ run_id, kind, packs: [{ pack_id, pack_rev }], per_pack?, seed?, pack_texts?, now }` | run (`{ snapshot, run_id, kind, cursor, total, finished, current }`) |
| `labPack` | `{}` | `PackSummary` of `atlas.solids` |
| `labReading` | `{ shape, radius_cm, height_cm, slice_percent }` | `{ measurements, table }` |

`sessionBegin` and the other session bindings accept `atlas.solids` rev 1 too. History
arrays are limited to 5 000 entries each and generated pack texts to 200; the history
bindings (`reviewQueue`, `knowledgeMap`, `calibration`) accept requests up to 32 MiB (the
others 2 MiB). For `knowledgeMap`, send only the sessions and review answers of the
mapped pack (and every run: a mixed check may hold its items). A built-in or lab pack is
always named by `pack_id` and `pack_rev`; pack text in the `atlas.` namespace is refused.
A review answer whose pack revision is not passed makes the call fail as `corrupt`: keep
the text of every generated pack revision the history names.

The `table` of `labReading` carries English default caption and column labels; the UI
shows its own catalog labels and reads only the rows.

## Web store

For parity with the native store and its export, the web store keeps the history in the
export's shapes (docs/export-schema.md, version 2):

- `reviews`: `{ skill: "pack/task", memory: ReviewState }` per skill (from
  `sessionReview` and `reviewAnswer`).
- `review_answers`: `ReviewAnswerRecord` `{ client_event, pack: [id, rev], task, kind,
  answer, grade, due_utc, submitted_utc }`, keyed by `client_event`. On restore the core
  grades the answer again and the grade must be exactly the one the rule gives (a correct
  delayed transfer may also be `first_try`, the 24 h downgrade).
- `evidence`: `EvidenceRecord` `{ attempt_id? | run_id? + item?, topic, reasoning?,
  confidence?, recorded_utc }`, keyed by `attempt:<id>` or `run:<id>:<item>`. A review
  answer's attempt identifier is `a-` and 40 hex digits of SHA-256 over
  `"review answer\n" + client_event` (`history::review_attempt_id`).
- Session and run snapshots as before; for a single-pack run keep its `pack_id`.

Only the type definitions and validation in `ui/src/lib/bridge` need these shapes; the
values are computed by the bindings.

## In the app (stage 04ui)

The screens reach every binding and command above through the content port
(`ui/src/lib/bridge/port.ts`): `invoke` in the desktop app, the atlas-web module in the web
demo (docs/ui-data.md, "Stage 04"). No screen grades, schedules or counts evidence itself.

### Evidence controls

`Evidence.svelte` sits next to every answer: the lesson (built-in and generated, with the
placement check), Practice › Review, practice runs, exams and mixed checks.

- "How sure are you?": a radio group 1 to 5 (Not sure, Unsure, Half sure, Sure, Certain).
  Arrow keys, Home and End move and choose; Delete or a second click on the chosen level
  clears it. "How did you think?" opens an optional text field (up to 2000 characters).
- Nothing is required and nothing changes the verdict: the core stores the evidence apart
  from the answer (D-62). An answer with no evidence sends none.
- Confidence comes **before the verdict**. The controls are placed before Check (or before
  the one-click choices, and before Next in exams), so the learner states it without
  knowing the result. That is what makes the calibration table honest; asking after the
  verdict would record how the learner feels about the result. The price is one more
  control before Check, kept quiet (small, muted, no colour until chosen).
- The evidence is part of the submission identity (`submissionKey`): a retry of the same
  answer with the same evidence replays the stored reply; another evidence is a new event.
  The controls clear after every answer.
- On a landscape phone (height up to 480 px) only the toggle shows until the learner opens
  it or chooses a level, so the answer row stays on one line.

### Review tab

Practice › Review (`ReviewPanel.svelte`, store `review.svelte.ts`) shows the head of the
core's queue (`review_queue` with the learner's local midnight as `day_start_utc`):

- "N of M today" from `answered_today` and `limit`, the items queued, and how many are held
  back by the daily limit; the next due time when nothing is left
  ("Nothing due · next tomorrow at 09:30").
- Each item shows why it is there: "Due for review", "Brought forward: the same mistake
  came up N times" (repair) or, for `delayed_transfer`, "Checking you still know this after
  a day". The answer goes through `review_answer` with the evidence; the verdict shows the
  misconception repair on a wrong answer and when the item comes back. The count on screen
  follows the answer at once; "Next" reads the queue again.
- Scene items use the topic's explorer, other items the shared answer input.
- Practice › Training keeps its topic-level rows (practice runs) and gains "Spaced review"
  (the queue's count, opening this tab) and "Mixed check".

### Knowledge map view

My plan › Map (`MapPanel.svelte`, store `map.svelte.ts`), also opened from the lesson header
(the map icon), for any pack: the plan's topics first, the other built-in topics, the Solids
lab and generated lessons (desktop).

- Nodes are buttons laid out in the core's layers (`layer`, `order`), top to bottom, links
  drawn as arrows from a task to the tasks that build on it (`LayerGraph.svelte`). Each
  node carries its category name and glyph, so colour is never the only cue.
- Category tokens (`--map-*` in tokens.css): delayed transfer filled success, first try
  outlined success, after retries accent, assisted warning, not yet danger, no evidence
  dashed neutral. A weak skill (fading evidence) is drawn dimmed with a dashed outline
  and says "weak" in its label.
- Keyboard: one tab stop; arrows move within and between layers, Home and End jump, Enter
  shows the task's details (category and what it means, the number of answers, the last
  one, whether it is a goal task).
- A Map / Table switch shows the same nodes as a table (task, evidence, step, needs first,
  answers, last answer). A legend lists the categories present, with counts.

### Calibration view

My plan › Progress gains "Confidence and results" (`CalibrationSection.svelte`) from
`calibration`: a table per topic (answers with a confidence, share right, mean confidence,
sure but wrong, unsure but right) and a chart of the share right at each confidence level
across topics, with a Chart / Table switch. Bars use the neutral `--plot` token on the
progress track; levels without answers show a dash and say so in their label. Empty until
an answer carries a confidence.

### Plan graph view

My plan › Curriculum has a List / Graph switch; the choice is the preference `plan_view`
(`list` or `graph`, stored natively and in the web store). The graph comes from
`plan_graph` with the done topics: done, current, next and locked nodes, arrows from a
topic to the topics that build on it, Enter opens the lesson (not when locked), and a table
alternative below. The plan request now sends each topic's `requires` (earlier topics
only). A plan stored before this stage has no prerequisites until it is edited, so its
graph is one layer. Opening the graph stores the starting plan when none is stored yet
(`ensureStored`).

### Mixed check view

Practice › Training › Mixed check starts `mixed_check_start` over the plan's topics (two
items each, at least two topics), in the thread `t-mixed`. Exam rules: no hints and no
repair until the end; each item names its topic. Leaving keeps the run (Resume or Discard
on Training, as for exams); the recap lists the items by topic with the repairs.

### Lab through the core

Lab › Solids reads its numbers from `lab_reading` (volume, slice area, table) and the
prediction is the core task `atlas.solids/predict-cone`, answered in an ordinary guided
session (thread `t-solids`, sessions `s-solids.predict-cone.guided`, then `-2`, `-3` for a
new round after a solved one). The feedback is the core's verdict, the volumes of both
shapes from `lab_reading` and the misconception repair. The UI holds no answer key; gate
02's `ui-no-grading` step has no lab exception any more.
