# atlas-core

The domain core of Atlas (stage 01, generic pack schema 2 in stage 01b). One Rust crate, compiled for the native host (`atlas-desktop`, stage 03) and for `wasm32-unknown-unknown` (`atlas-web`, the web demo of stage 02). Both builds run the same source, so a preview in the browser and a graded result in the native host agree exactly.

API reference: `cargo doc -p atlas-core --no-deps --open` (every public item is documented).

## Rules the core keeps

| Rule | How it is enforced |
|---|---|
| No I/O, no clock, no unseeded randomness, no hash-order iteration | Identifiers and time (`UtcMillis`) are arguments. The only random source is `rng::SplitMix64`, always seeded. Collections are `Vec` and `BTreeMap`/`BTreeSet`. The gate refuses files, network, environment, threads and clocks in `crates/core/src` and crates that bring them, and builds the pure layer for wasm32. |
| No `unsafe` | `#![forbid(unsafe_code)]`, checked by the gate. |
| Untrusted input never panics | Packs and wire messages pass size and nesting limits before parsing, the version is checked before the typed parse, unknown fields are denied. Property tests feed arbitrary JSON, random text, truncated and mutated packs and random expressions (`tests/adversarial.rs`). |
| No code from a pack is run | Expressions are parsed by the core's own grammar (`expr`) into a small tree and evaluated as arithmetic; there is no `eval`, no names beyond declared variables, `pi`, `e` and seven functions. |
| Nothing changes on error | Every mutating operation validates first and returns a typed error without side effects. |
| Views never see answer keys | `SessionView`, `TaskView`, `ItemView` and receipts are built without the key (goal, correct option, order, expected value or expression, catalogued wrong answers); scenes reach views as `SceneView`, where a `function_plot` is sampled points, never its expression, and the validator refuses a plot equal to the expression answer (`scene_reveals_answer`); exam receipts omit correctness and the misconception. Tests assert the serialized views contain none of them for every answer kind. |

## Module map

| Module | Responsibility | Key types |
|---|---|---|
| `model` | Typed opaque IDs (1–64 bytes of `A-Z a-z 0-9 . _ -`), injected time, pack revision, learning modes and the assistance policy of each mode | `PackId`, `TaskId`, `SessionId`, `AttemptId`, `ClientEventId`, `RequestId`, `RunId`, `NodeId`, `UtcMillis`, `Mode`, `AttemptMode`, `AssistancePolicy` |
| `limits` | Size and depth limits for untrusted JSON, checked without parsing | `MAX_PACK_BYTES` (512 KiB), `MAX_PACK_DEPTH` (16), `MAX_TASKS` (100), `MAX_WIRE_BYTES` (64 KiB), `MAX_WIRE_DEPTH` (12) |
| `pack` | Pack schema 3 (read only on request: `CheckOptions::schema3`): what a task is for, skills, hypotheses and families of instances (`pack::family`: instances as ordinary tasks with stable identifiers, structure keys, the two components of an ordering with a separator, tags of wrong rules, picking an instance for the lesson or a delayed check; `pack::oracle`: the closed list of named measures, oracles, derived parameters, structure keys and rule models, the only place that knows a subject); `Pack::resolve` finds a task or an instance and `Pack::listed` leaves out reserve tasks. Pack schema 1 (reference format) and schema 2 (generic, docs/packs.md): parsing, validation with every issue collected under a stable code and a JSON Pointer, `Pack::check` reports, the prerequisite graph (`pack::graph`: cycles, unreachable goals, orphans), scenes with mandatory recomputed tables, misconceptions, sources, canonical JSON and SHA-256 digest, next-task resolution, an in-memory catalog that refuses a changed digest at the same revision | `Pack`, `Task`, `TaskView`, `Scene`, `Table`, `Misconception`, `Source`, `SourceRef`, `Report`, `Problem`, `PackRef`, `PackError`, `PackIssue`, `IssueKind`, `PackCatalog`, `all_codes` |
| `scene` | Parameter domains of the seven topics in integer pack units, validated states, equivalence (0° = 360°), read-outs and sample tables independent of any viewport; `scene::vertex_form` math; `scene::solid` cone and cylinder geometry and the `scene_3d` proposal contract; `scene::unit_circle` (unchanged from D1). `scene::view`: the board a host may draw (`Board`): the open capabilities, the parameters with their state, the point of the model, the readout, the trace up to the state, the plot, the table and the marks of an explanation (`step`, `start`, `target`), each present only when its channel is open | `SceneKind`, `ParamSpec`, `SceneState`, `SceneError`, `SolidParams`, `SolidProposal`, `view::{Board, Mark, MarkRole, ParamView, Plot}` |
| `answer` | What a learner submits, the hidden contract of eight kinds (scene, numeric, integer, boolean, choice, multi-select, sequence, expression), grading with feedback that names the first error without revealing the answer, the input spec a view needs | `Answer`, `Expected`, `Verdict`, `Feedback`, `InputSpec`, `ChoiceOption`, `VarDomain`, `AnswerError` |
| `answer::read` | What a learner wrote, read once at submission into what is graded and recorded (docs/packs.md, "Answer kinds"); grading itself stays strict, so stored verdicts never change | `Expected::read`, `schedule::read_review_answer` |
| `expr` | Safe arithmetic grammar for expression answers and `function_plot` scenes: tokenizer and parser with size, node and depth limits, evaluation, seeded sample points, comparison within tolerance | `Expr`, `ExprError`, `Comparison`, `sample_points`, `compare` |
| `session` | One task in one mode with one seed: sequenced drafts, help from the one ladder recorded before it is shown and keyed by client event, the offer and the one confirmation of the solution, immutable attempts keyed by client event, receipts, evidence categories, validated snapshots | `Session`, `SessionView`, `HintLevel`, `HintContent`, `Help`, `Attempt`, `Receipt`, `Submission`, `Evidence`, `SessionError` |
| `pedagogy` | Help rules shared by every host, provider and subject. `ladder`: the one help ladder: Focus, Principle, Example, Solution, strictly in order, absent levels skipped; the position a tutor request carries; authored example and solution steps of an instance. `capabilities`: what of a scene is open at a stage of a task (before the answer or the prediction, while a fixed prediction is tested, after the end), from its objective, its interaction and its `open` list. `next_step`: the course of a lesson from the history of sessions: the steps in order with their state, the optional checks, the checks worth a look now, the fresh instance to do on one's own. `episode`: one task from its opening to its end: phase, outcome, when the tutor may ask a guiding question (at most `Params::guiding_turns` per task, one without something new from the learner, none after the second "I'm stuck" or after "Stop questions"), and the list of actions allowed now | `HintLevel`, `Rungs`, `next`, `position`, `Authored`, `Phase`, `Outcome`, `Leave`, `TurnKind`, `Settings`, `Branch`, `Initiative`, `Origin`, `Allowed`, `Facts`, `Stuck`, `GuidingRefusal`, `guiding`, `allowed`, `capabilities::{Stage, allowed}`, `next_step::{Record, Lesson, LessonStep, StepKind, StepState, lesson}` (session side: `Rules`, `TutorTurn`, `Turn`) |
| `params` | The versioned pilot parameters, one place for every tunable number of the tutor pedagogy; a rule takes the value as an argument | `Params`, `PARAMS_VERSION` |
| `assessment` | Quick check, placement, exam, review and delayed transfer runs: seeded item order, cursor, pending input, interruption and resume, help locked until finish, score and explanations after finish; mixed-topic checks over several packs (stage 04) | `AssessmentRun`, `Item`, `ItemSource`, `ItemView`, `AssessmentResult`, `AssessmentError`, `mixed_items` |
| `plan` | Time budget with a 15% reserve, prerequisite ordering (cycles refused), weekly schedule and gap, proposals with a diff, placement, apply against a base revision, undo | `StudyConstraints`, `Budget`, `PlanNode`, `PlanContent`, `Proposal`, `Change`, `PlanBook`, `PlanRev`, `PlanError` |
| `review` | Review scheduling behind a small trait: honest evidence categories and their rating rule, the delayed-transfer rule, review states (stage 01 `FixedDelay` states stay readable) | `ReviewScheduler`, `FixedDelay`, `ReviewState`, `ReviewOutcome`, `Grade`, `Memory`, `honest_grade`, `SchedulerInfo` |
| `schedule` | Stage 04 (D-30, docs/learning.md): FSRS-6 behind `ReviewScheduler`, the due queue with a daily limit and seeded interleaving across topics, delayed transfers, the misconception repair rule, review answers graded at once | `Fsrs`, `Card`, `due_queue`, `QueueItem`, `QueueReason`, `ReviewKind`, `repair_targets`, `review_answer`, `ReviewReceipt`, `ReviewError` |
| `evidence` | Stage 04 (D-62): the learner's reasoning and confidence on an answer (validated, never graded) and calibration per topic | `AnswerEvidence`, `EvidenceError`, `CalibrationRecord`, `TopicCalibration`, `calibration` |
| `history` | Stage 04: review answers and evidence records in their stored shape, and the derivations both hosts share (misconception events, per-task evidence, calibration records, the review memory after a lesson task) | `ReviewAnswerRecord`, `EvidenceRecord`, `review_attempt_id`, `receipt_for`, `task_evidence`, `calibration_records`, `session_review` |
| `map` | Stage 04 (D-63): the knowledge map of a pack coloured by evidence, and the plan graph with node states, both with a topological layer layout | `knowledge_map`, `KnowledgeMap`, `MapCategory`, `plan_graph`, `PlanGraph`, `NodeState` |
| `lab` | Stage 04: the solids lab pack (`atlas.solids`, scene type `solid`) and its live readings | `SOLIDS_PACK`, `solids_pack`, `LabControls`, `LabReading`, `reading` |
| `port` | Wire version 1: tagged requests and responses, decoding with limits and version check, error envelopes with stable codes and safe messages | `Request`, `Response`, `AttemptCommitted`, `ErrorEnvelope`, `ErrorCode`, `decode_request`, `decode_response`, `encode` |
| `rng` | Seeded SplitMix64 with unbiased `below` and Fisher–Yates `shuffle` | `SplitMix64` |
| `digest` | SHA-256 in lowercase hex | `sha256_hex` |

## Invariants

Packs (`pack`):

- Refused in this order: too large or too deep (`PackError::Limit`), not JSON (`Syntax`), `schema` other than 1 or 2 (`UnsupportedSchema`, reported before anything else so a newer pack is not misdiagnosed), then: schema 1 wrong shape or unknown field (`Shape`), schema 1 and 2 semantic issues all at once (`Invalid`). Schema 2 reports shape problems as issues too (`missing_field`, `unknown_field`, `wrong_type` with their paths), so one report lists everything, capped at 500.
- Every issue has a stable code (`IssueKind::code`, `all_codes()`) and a JSON Pointer path; `Pack::check(text)` returns a `Report {valid, schema, digest, problems: [{code, path, message}]}` for authors, the demo and model-repair loops. docs/packs.md lists every code; gate 01b fails if one is missing.
- Schema 1: every prerequisite names an earlier task (`prerequisite_order`), so order rules out cycles; goals are the tasks nothing requires. Schema 2: tasks in any order; the graph must be acyclic (`prerequisite_cycle`), every listed goal reachable (`goal_unreachable`) and every task on the way to a goal (`orphan_task`).
- Every schema 2 task has an answer contract (`answer_missing`, `unknown_answer_kind` otherwise); scenes are one of nine kinds, model parameters inside their domains, and every scene has a table that the core recomputes (`table_mismatch` beyond 10⁻³). Catalogued wrong answers must be gradable and graded wrong. Source references resolve to an excerpt and lie inside its location.
- A scene goal is whole numbers inside the scene's domains, never `a2 = 0` for vertex form, never equal to the start. Text is non-empty, bounded and free of control characters.
- The digest is SHA-256 of the canonical JSON: schema 1 keeps its fixed field order (digests of stage 01 are unchanged); schema 2 sorts keys and writes defaults out (`rel_tol: 0`, empty lists). Reformatting, reordering keys or spelling out a default does not change the digest; any content change does. `PackCatalog::insert` refuses the same ID and revision with another digest.

Scenes (`scene`): values are integers in pack units. Vertex form `[a2, h, k]` means `y = (a2/2)(x − h)² + k` with `a2 ∈ −6..6`, `h, k ∈ −3..3`. Line `[m2, b]` means `y = (m2/2)x + b`. Angles are 0..360 degrees. Ohm's law uses 0..16 V across 4 Ω. Halving and powers of two use 0..6. Exact anchors (sin 90° = 1, not 0.9999…) come from `unit_circle::sine_height`.

Answers (`answer`): scene states, integers, booleans and keys compare exactly; 0° and 360° are equivalent; numeric answers pass within `max(abs_tol, rel_tol·|value|)` and `-0` equals `0`; multi-selects compare as sets; sequences by order; expressions are evaluated at `samples` points drawn with a fixed seed (`EXPR_SEED`) from the declared domains and must agree, within tolerance, wherever the key is defined (the key must be defined on at least half of them). A kind mismatch, an unknown key or an unparsable expression is an error, not a wrong answer, and records nothing. Wrong feedback is `CheckParameter { param }` (the first wrong parameter), `WrongChoice`, `CheckPosition { position }` (first misplaced item, 1-based) or `WrongValue`; it never contains the key. `Expected::input(seed)` gives the `InputSpec` for the control (options, sequence items shuffled by the seed and never already in order, unit, variables).

Expressions (`expr`) are pure functions of their text and point; `sin`, `cos`, `exp` and `ln` come from Rust's `f64`, which may differ by one unit in the last place between native and wasm32 builds. Grading tolerances (at least 10⁻⁶ by default) and table tolerances (10⁻³) absorb that, so both builds give the same verdicts; exact equality of expression values across builds is not promised.

Sessions (`session`):

- Attempt identity: the client event. Same event and same answer digest returns the original receipt with `replayed = true` and records nothing; same event and another answer is `Conflict` (wire message identical to `reference/contracts/port.json`). A reused attempt ID is refused.
- Attempts are immutable and numbered 1, 2, 3…; no attempt follows a correct one. Each carries the hints received before it and whether the worked solution was seen. Help after success is refused, so it can never be counted retroactively.
- Mode policy (`Mode::policy`): guided allows hints and the tutor; solo and review allow neither; exam allows neither, takes one answer and withholds correctness (`correct`, `feedback`, `solved` are `None` in the receipt and the view). Exam and solo attempts always have zero hints, matching the `CHECK` constraints of `001.sql` and `002.sql`.
- Evidence: `Unknown` (no attempt), `NotYet`, `FirstTry`, `AfterRetries`, `Assisted` (hints or the solution before success), `Eliminated` (solved without help after a wrong pick from a finite set of answers: only the first submission of such an answer is graded). One rule, `session::classify`, produces it. A solved choice answer is weak evidence (`is_weak_evidence`); `Expected::guess_space` says whether an answer is picked from a finite set and how large the set is.
- A wrong answer that equals a catalogued one (`Task::diagnose`, same equivalence as grading) records the misconception tag on the attempt; the receipt carries `Repair {tag, repair}` (not in exam, where the attempt keeps the tag for later). On restore the tag is recomputed and must match.
- Tasks without a model scene have no draft: `save_draft` is refused. Help is one ladder (`pedagogy::ladder`): a request names no level, the session gives the lowest level the task has above the highest one shown, and a level the task lacks is skipped (a task without a scene has no Focus). The solution needs every lower level, an offer and one confirmation; it is `HintContent::Solution { goal, steps }` for a scene and `HintContent::Answer { answer, steps }` otherwise. Keys in that answer are option keys; the view shows their texts from the task's `InputSpec`, which lists every key a solution can contain.
- Episode (`pedagogy::episode`, methods of `Session`): tutor replies shown while the task is open (`tutor_turn`) are help and not a level of the ladder; "I'm stuck" (`stuck`) is neither help nor an attempt; `close` records an explicit leave. `phase()` is derived (`before_commit`, `open`, `done`); `outcome()` is `None` while the task is open and while an exam withholds correctness, so closing the application is never an outcome. The confirmed solution of the ladder or a leave finishes the task: later submissions are `EpisodeDone`. A session written before the ladder, with the old worked example, keeps taking answers as it did. Leaving an answered exam item is `ExamAnswerLocked` whatever the answer was. `Grade::of_outcome` maps an outcome to a category: solution viewed is assisted, left after a wrong submission is not yet, skipped and abandoned are none. `learner_wrote(event)` marks a learner message (the "new information" a second guiding reply needs; a repeated event adds nothing). `tutor_turn` takes the kind of the reply (from the structure of the tutor's reply, never its text) and its origin; an unprompted reply is recorded only where `Allowed::auto_question` holds. Any recorded reply turns a later success into `Assisted`. The ladder methods take the protected context as an argument. `Rules` has no default. "I'm stuck" keeps at most 8 records; further presses change nothing. After the task is finished a reply to the learner is shown without being recorded (`ask_tutor` true, `reply_counts_as_help` false). `allowed(&Rules)` lists what a host may offer now; every event (attempt, hint, reply, stuck, leave) is unique across the session, so one click is one record.
- Predictions and the board (`Session::prediction`, `observe`, `explanation`, `board`): a task with `interaction: predict` takes one submission, the prediction. Until it is observed (`observe`: the model at the state the task names, or the learner's declaration; the same event twice is one record) `receipt` and `view` carry no correctness, and `submit`, `request_hint`, `offer_solution` and `close` answer `PredictionFixed` whatever the prediction was; a graded prediction refuses hints before it is fixed (`HintsUnavailable`). `explanation()` gives the solution steps once the prediction is observed; it is not help. `board(at, show)` is the only description of the scene for a schema 3 task: `at` moves the model only where the controls are open, `show` (`Show::Intro`, `Show::Help`, `Show::Explanation`) adds the marks of a step that was shown, and a solution builds its marks up step by step. `Grade::of_outcome` is `None` for a formative task.
- Attempt identity uses `Answer::digest`, in which a multi-select is a set: a retry with the same keys in another order replays. Sequences stay order-sensitive.
- Drafts carry a strictly increasing sequence; an older or equal one is `StaleDraft`. A committed attempt keeps its own answer when the draft moves on.
- A snapshot (`serde` of `Session`) is re-validated on restore: ordinals, modes, digests, unique events and IDs, a valid task goal, at most one exam attempt, hint records in order and none after success, evented help records carrying the content of their own level in ladder order, a valid pending offer, tutor replies and stuck records in bounds with unique events, no submission after a shown solution or a leave, each attempt's hint count and solution flag equal to the hints recorded before it, and its grading recomputed from the goal (stored `correct`/`feedback` are never trusted). A snapshot cannot prove it belongs to its pack: the host calls `Session::verify_against(&pack)` after resolving the pack.

Assessments (`assessment`): items carry the task's scene (`Item.scene`: start state or expression and the non-visual table; a scene goal must fit the start); `ItemView.scene` shows it. Delayed transfer refuses items that can be answered by picking (choice, true/false, multi-select, sequence: `GuessableItem`), so it records only produced answers. Up to 100 items (`MAX_ITEMS` = `MAX_TASKS`, so every valid pack fits); the order is a seeded shuffle fixed at start; the view of the current item has no key; `request_help` and `result` fail until `finish`; `finish` needs every item answered and is idempotent (keeps the first finish time); a finished run accepts no input; snapshots resume with the same cursor and pending input.

Plans (`plan`): `budget` keeps `⌊weekly × 85 / 100⌋` for study per week and splits it into one block per day with the remainder on the last (worked example 4 × 30 min, 4 weeks: 480 min, 72 reserve, 102 per week as 25, 25, 25, 27). Nodes are ordered with prerequisites first, keeping the input order among ready nodes. A proposal records its base revision; `apply` refuses a stale base (`Conflict`) or a proposal that drops completed nodes; revisions are immutable and `undo` moves the active pointer to the parent. Placement moves passed nodes to the end; skipped nodes stay where they are.

Review (`review`): a scheduler is a pure function of the previous state, the outcome and `now`. Every state records the scheduler's name, version and parameters.

## The learning loop (stage 04)

Spaced review under FSRS, evidence fields, calibration, the knowledge map, the plan graph,
mixed checks, the solids lab and the repair rule are specified in docs/learning.md,
together with the native and web API. Pack scenes gain the `solid` type (docs/packs.md).

WASM bindings added in stage 04 (request and response shapes in docs/learning.md):

| Binding | Purpose |
|---|---|
| `evidenceCheck` | validate reasoning text and confidence before storing them |
| `sessionReview` | review state of one session's tasks |
| `scheduleNext` | next FSRS memory state and due time for one answer |
| `reviewQueue` | today's due review items, interleaved, with the daily limit |
| `reviewAnswer` | grade a review answer and return its receipt |
| `knowledgeMap` | pack nodes and links coloured by evidence, with layers |
| `calibration` | confidence against correctness per topic |
| `planGraph` | plan prerequisite graph with done, current, next and locked states |
| `mixedCheckStart` | start a check interleaved across several packs |
| `labPack` | the solids lab pack |
| `labReading` | volume and slice area for one solid, computed by the core |

The tutor bindings of stage 05ui (`tutorLocal`, `tutorSkills`) are in docs/ui-data.md, Tutor port.

The draft bindings (cargo feature `draft-lesson`, built by `automation/build-wasm.sh --draft` only; the shipped package has none of them) open the schema 3 draft of the sine lesson for the guided lesson of the development build. Each takes and returns a session snapshot; shapes are in docs/ui-data.md, Guided lesson:

| Binding | What it does |
|---|---|
| `draftPack` | Identity and digest of the draft pack |
| `draftCourse` | The course (`pedagogy::next_step::lesson`) after the given snapshots |
| `draftBegin`, `draftOpen` | Begins a session of a task; restores one from its snapshot |
| `draftSubmit` | An attempt, or the commitment of a prediction |
| `draftObserve` | The test of a committed prediction, by the state of the model or by the learner's word |
| `draftHint` | The next level of the ladder |
| `draftSolutionOffer`, `draftSolutionDecline`, `draftSolutionConfirm` | The confirmation before the solution |
| `draftClose` | Skip or leave |
| `draftBoard` | What may be drawn of the scene now (`scene::view`) |
| `draftPractice` | A fresh instance of a practice family (`Pack::pick_instance`), passing over instances built on parameter values the caller lists as already disclosed; the primary form and reserve tasks are not served |

## How the web demo calls the core (stage 02)

`atlas-web` (`crates/web`) is a thin `wasm-bindgen` wrapper with no rules of its own: stateless JSON functions over snapshots. The TypeScript web adapter (`ui/src/lib/bridge/webstore.ts`, see [ui-data.md](ui-data.md)) keeps the state in browser storage and the core computes every transition, so the web demo and the native host grade the same answer the same way.

Every binding takes one JSON string and returns `{"ok": …}` or `{"err": ErrorPayload}` with the store's error shape (`code`, `message`, `retryable`, `detail`, and `answer` for an unreadable expression, see below). A binding never panics on bad input: unknown fields, a damaged snapshot or an unknown pack are typed errors (`invalid`, `corrupt`, `pack`, `session`, `assessment`, `plan`). Identifiers follow the native store: an attempt is `a-` and 40 hex digits of SHA-256 over the session and the client event, so a retried event replays the same attempt in both hosts.

| Binding | Request | Reply |
|---|---|---|
| `sineHeight` | angle in degrees (number) | `sin θ` (number); D1 sample, unchanged |
| `coreVersion` | none | the crate version |
| `packCatalog` | none | key-free `PackSummary[]` of the seven built-in packs (same as the host's `pack_list`) |
| `sessionBegin` | `{session_id, pack_id, pack_rev, task_id, mode, seed?}` | `{snapshot, view, task}`: `SessionView` (with `input: InputSpec` and `policy`) and the key-free `TaskView` |
| `sessionOpen` | `{snapshot}` | `{snapshot, view, task}`, the snapshot re-validated against its pack |
| `sessionReceipts` | `{snapshot}` | `[{receipt, submitted_utc}]`: every recorded attempt's receipt, re-derived by replaying its event (a restore checks stored receipts against these) |
| `draftSave` | `{snapshot, seq, scene}` | `{snapshot, view, task}`; a lower `seq` is `stale` |
| `hintRequest` | `{snapshot, client_event, now}` | `{snapshot, view, task, hint, level, replayed}`: the next level below the solution, decided by the core; the same event returns the same record; refused in solo, review and exam sessions, when nothing is left and when only the solution is left |
| `solutionOffer`, `solutionDecline` | `{snapshot}` | `{snapshot, view, task}`: the solution waits for its confirmation, or no longer does; nothing is shown or recorded as help |
| `solutionConfirm` | `{snapshot, client_event, now}` | `{snapshot, view, task, hint, level, replayed}`: the one confirmation of an offered solution; later confirmations return the same record |
| `attemptSubmit` | `{snapshot, client_event, answer, now}` | `{snapshot, view, task, receipt, replayed, next, attempt_id}` (only the id: the receipt alone carries the grading, withheld in an exam); the same event and answer replays the receipt, another answer is `conflict` |
| `runStart` | `{run_id, kind, pack_id, pack_rev, seed?, now}` | run: `{snapshot, run_id, kind, cursor, total, finished, current}` |
| `runStatus` | `{snapshot}` | run |
| `runPendingSave` | `{snapshot, text}` | run (the unsent answer of the current item, restored on Resume) |
| `runAnswer` | `{snapshot, answer}` | run; no verdict until the end |
| `runFinish` | `{snapshot, now}` | `{snapshot, result}` with the explanations; idempotent |
| `planPropose` | `{book, goal, constraints, nodes}` | `Proposal` (diff, budget, gap) |
| `planProposePlacement` | `{book, passed}` | `Proposal` |
| `planApply` | `{book, proposal, completed?}` | `{book, rev}` |
| `planUndo` | `{book}` | `{book, rev}` |
| `planCheck` | `{book}` | the validated `PlanBook` (start-up and restore check) |

Rules the bindings keep for the UI:

- Render the answer control from `SessionView.input` (`InputSpec`, tagged by `kind`: `scene`, `choice_index`, `numeric` with `unit`, `integer`, `boolean`, `choice`, `multi_select`, `sequence` with items in their starting order, `expression` with variable names). Submit in the wire forms of `Answer` (docs/packs.md).
- A receipt's `misconception` (`{tag, repair}`) is the repair text to show after a wrong answer. Exam sessions withhold `correct`, `feedback` and `misconception`; exam and solo sessions refuse hints (`policy.hints` is false).
- An expression the core cannot read is refused with the wire error's `answer` field (U3 of review 01b): `{kind: "expression", code, at?, expected?, token?}`, where `at` is the character offset (0-based) of the failure. The UI shows "Check character n" with `n = at + 1`. It is not an attempt.
- The bridge supplies identifiers and time (`now`); the core never asks for them.

## How the native host will call the core (stage 03)

The host validates every message again with `port::decode_request` (never trusting the UI), resolves the exact pack through `PackCatalog::resolve` (ID, revision and digest), and recomputes every graded result from the stored task and submitted answer. The WASM result is only a preview.

For `attempt_submit`, inside one SQLite transaction: load the session snapshot (its restore re-validates it), call `Session::verify_against(&pack)`, then `Session::submit(event, answer, attempt_id, now)`. On a replay return the stored receipt; on `Conflict` return `ErrorEnvelope::from_session`. Otherwise insert `attempt` (`mode` from `Attempt::mode`, `hints`, `correct`, `submitted_utc`, the answer JSON as `state_json`), `submission` (`client_event`, `payload_digest` = `Attempt::answer_digest`, the receipt as `result_json`), update the session snapshot and the review row (`ReviewScheduler::next`), append the message, commit, then reply. Mapping to the reference schema: `session.mode` is `Mode`, `session.hints` is the hint count, `session.seq` is the draft sequence, `pack.digest` is `Pack::digest()` and `pack.body` is `Pack::canonical_json()`.

Plans map to `plan(rev, parent_rev, status)`: the active revision is `status='active'`, earlier ones `archived`. Assessment runs map to `assessment_run(cursor, state_json, finished_utc)` with the `AssessmentRun` snapshot as `state_json`.

## How a pack drafter will call the core (stage 05b)

The model drafts a schema 2 pack; the host calls `Pack::check(text)`. If `valid` is false, it sends the `problems` (code, path, message) back with the matching rows of docs/packs.md and asks for a corrected pack, a bounded number of times. Only a valid pack is stored, by digest. `packs/fixtures/invalid/` holds model-style mistakes with their expected codes for prompt tests. The validator is the safety net, not the prompt: a pack that passes has a checkable answer for every task, an acyclic graph with reachable goals, bounded scenes with recomputed tables, and sources that resolve. Whether the content is true beyond what the core can recompute (prose, option texts, misconception wording) still needs review.

## Not in stage 01

- FSRS scheduling (stage 04, behind `ReviewScheduler`).
- Typed assessment templates that generate fresh numeric variants from the seed (stage 04); today items come from pack tasks or are built by the caller.
- Skill registry, routing and model-output validation beyond the `scene_3d` proposal and pack validation (stage 05).
- Threads, messages, notes and persistence (stage 03).
