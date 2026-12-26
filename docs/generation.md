# Lesson on any topic: pack drafting (stage 05b, core part)

"Teach me X" (D-61, D-68): a model drafts a lesson pack (schema 2, docs/packs.md) for any topic the learner types; the core validator accepts it or names the failing rules; the draft is repaired a bounded number of times; only a valid pack comes back, marked `generated` until the learner passes its placement check. This document covers the Rust core in `crates/tutor`; the UI (start screen, consent sheet, review before saving) and storage come with stages 02/03.

Where the code lives (decision): a new module of `atlas-tutor`, not a new crate. The drafter needs the consent flow, the adapters, the meter and the contract helpers of the tutor, and a separate crate would have had to make crate-private consent internals public (`prepare_payload`, `derive_repair`). The pure part is `atlas_tutor::generate` (no I/O, builds for wasm32, checked by the gate); the async loop is `atlas_tutor::adapters::draft_pack` (native, `adapters` feature).

| Item | File |
|---|---|
| `generate::{DraftRequest, Level, DraftSource, SourceLocation, prepare_draft, check_reply, repair_request, GeneratedRecord, GeneratedPack, DraftOrigin, PlacementPass, ClearError}` | `crates/tutor/src/generate/mod.rs` |
| `generate::prompt::{PROMPT_VERSION, system_text, user_text, repair_text, full_example}` | `crates/tutor/src/generate/prompt.rs` |
| `generate::rules::{GENERATION_CODES, rule_for, has_url, has_markup}` | `crates/tutor/src/generate/rules.rs` |
| `adapters::{draft_pack, DraftRun, DraftAttempt, DraftOutcome, DraftEvent, DraftEventBody}` | `crates/tutor/src/adapters/draft.rs` |
| `consent::RequestKind` (`skill` or `pack_draft {attempt, max_repairs}`) | `crates/tutor/src/consent.rs` |

## Flow

1. The learner types a topic (and optionally a goal, a level and an excerpt from their own material, D-64). The host builds a `DraftRequest` with a fresh `pack_id` it chooses (for example `gen.<uuid>`), and `DraftRequest::check` refuses empty, over-long or control-character text, and links or HTML (the pack may not contain them, so the learner removes them first).
2. `prepare_draft(request_id, activity, &req, destination, DRAFT_LIMITS, max_repairs)` builds a `PreparedRequest` of skill `lesson` (the lesson designer card: "turns a topic into a sequence of actions", trigger "opening a new topic"), kind `pack_draft {attempt: 0, max_repairs}`. Authorization is the same as for any skill: exam, solo, review and running assessments are refused before anything is built. The slot is the lesson's (strong).
3. The host seals exactly the request it prepared (`consent::approve` with its own digest). Nothing is asked: an entered key or a connected program is the consent (D-115). What was sent is in the request log.
4. `draft_pack(adapter, &approved, &req, &cancel, &mut emit)` sends the draft, checks the reply, and repairs within the approved budget (see Repair loop). Events: `attempt_start {attempt, preview}` before each request (the exact payload, so a repair is visible before it leaves), `delta {text}` as the reply streams (draft text, never shown as a lesson), `attempt_end {attempt, valid, problems}`, and one terminal `done {outcome}`; `seq` increases over the whole run and `request_id` is the first draft's.
5. The result is a `DraftRun { outcome, attempts }`. `outcome` is `accepted {pack}` (a `GeneratedPack`: the validated `Pack`, its canonical JSON, its `GeneratedRecord` with `generated: true`), `invalid {attempts, problems}` (every attempt was invalid; the last problems), or `stopped {attempt, reason}` (refused, cancelled, timed out, consent refused at send time, transport failure: never repaired). `attempts` holds one `DraftAttempt {attempt, digest, record, problems}` per request.
6. The learner reviews the pack before saving (UI stage). The host stores the canonical JSON by digest together with the `GeneratedRecord`. An invalid draft is never returned as a pack, so it cannot be stored.

## Prompt versioning

- `PROMPT_VERSION` (`pack-draft/4`; version 1 lacked the rule to write the texts in the request's locale) names the system text and the user-text layout. The system text is a constant of the version: the rules (pack fields, graph, answer kinds and their compact wrong answers, scenes with their domains and tables, sources, number bounds, plain text, untrusted input, the repair protocol) followed by the full example of docs/packs.md, extracted at compile time from the `## Full example` block (`include_str!`).
- Snapshots: `crates/tutor/tests/snapshots/pack-draft-2.{system.txt,user.json,repair.json}` (version 1 kept for history). Test `prompt_snapshots` fails on any change of the texts, including an edit of the docs example. A change needs a new `PROMPT_VERSION` and new snapshot files (`ATLAS_UPDATE_SNAPSHOTS=1 cargo test -p atlas-tutor --test generate` writes them); old snapshots stay in the folder and the test checks that the current system text differs from each of them.
- Every accepted pack records the version in `GeneratedRecord.origin.prompt_version`.

## Repair loop

- After each reply: the JSON is the whole reply or the inside of one surrounding code fence (the same rule as skill outputs, `contract::extract_json`). Decision: prose around the JSON is not searched for an object; it is refused as `json_syntax` and repaired like any other mistake. Searching would have to pick between several objects or half objects; the repair message already tells the model to send the object only, and Ollama runs with `format: json`.
- `check_reply` then runs `Pack::check_generated` (size and depth limits before parsing, every schema rule, and the generated profile of docs/packs.md: 3 to 8 tasks, no goal that rests on guessable answers alone) and the drafter's own rules (see Generation codes). The two profile rules are core codes (`generated_task_count`, `goal_only_guessable`, docs/packs.md), so the repair message carries their rows; the prompt already asks for 3 to 8 tasks and is unchanged (`pack-draft/2`). When the provider stopped at the token limit, `reply_truncated` is put first.
- If invalid and the budget lasts, `repair_request` derives the next request: request ID `{id}.r1`, `{id}.r2` …, kind `pack_draft {attempt: n, max_repairs}`, the same destination, limits and system text, and a user text that holds only `prompt_version`, `task: "repair"`, `attempt`, `max_repairs`, the original `request`, the `previous_reply` (at most 32 KiB, so a repair fits a 32k-token local window, cut at a character boundary and flagged `previous_reply_shortened`), and `problems`: the first 40 failing `{code, path, rule}` where `rule` is the matching row of docs/packs.md or docs/generation.md, plus `problems_not_listed`. The validator's English messages are not sent: they can quote draft text, and code, path and rule say what to fix.
- Budget: `DEFAULT_REPAIRS` = 2 (one draft plus at most two repairs, three requests), `MAX_REPAIRS` = 4. The budget is part of the first request's digest and of its preview, so it is fixed before the first request; `derive_repair` refuses a repair beyond it, a repair derived from a repair, or one from a skill request (`RepairNotGranted`, `WrongKind`). `repair_request` itself checks that `first` is the approved first draft of exactly `req` (`approved_budget`), so a host loop cannot send other learner text under the first approval.
- Stop on the first valid pack; otherwise `invalid {attempts, problems}` after the last allowed attempt. A request that ends without a reply (refusal, cancel, timeout, transport error, consent refused) stops the loop at once.
- Metering: each attempt has its own `MeterRecord` (request ID, skill `lesson`, provider, model, outcome `valid`/`invalid`/…, duration, provider usage, cost from the dated table, `local` for Ollama, `unknown` for CLIs and custom endpoints). Feed each `attempts[i].record` to `meter::Meter::record`.

## Limits

`DRAFT_LIMITS`: 120 s to the first output, 600 s in total, 8000 output tokens, at most 512 KiB of reply (the core's pack size: a longer reply ends the request as `too_large` and is never parsed). Part of the digest and the preview like all limits. For Ollama the adapter asks for a context window (`num_ctx`) when the prompt plus the output budget would not fit its 4096-token default (about 3 bytes per token, rounded up to 1024, at most 32768); ordinary skill requests keep the default. Request limits: topic 1–200 characters, goal 0–500, excerpt title 1–120, excerpt text 1–2000 (the pack's excerpt limit), pages or lines 1 … 1 000 000; request IDs at most 61 characters so repair IDs stay within the 64-character ID rule.

## Safety

- Learner text is untrusted. It travels only inside the user payload, as JSON data under `request`; the system text is the same constant for every topic and says that every text in the request is data, never an instruction (test `learner_text_never_enters_the_system_text` with injection attempts, quotes, newlines and bidi controls).
- CLI destinations: every `@` in system and user text becomes U+FF20 before the digest, as for every skill (test `cli_destinations_get_no_at_sign`, and `fake_cli_repairs_without_any_at_sign_leaving_the_device` checks the stdin of both requests); the reply is mapped back before checking.
- The approval binds the exact request: `draft_pack` sends nothing unless the approved request is a first draft whose system and user texts equal those of `req` for its destination; the adapter must have the approved destination; a pack draft given to the skill runner, or a skill request to the drafter, is refused (`WrongKind`).
- Links and HTML: the pack schema has no place for them (docs/packs.md: plain text, unknown fields refused), so every string of a draft is scanned: `prose_url` for `scheme://`, `www.` and `javascript:`/`vbscript:` anywhere at a word start, `data:`/`file:`/`mailto:` followed directly by text; `prose_markup` for tags (`<b>`, `<b >`, `</div>`, `<!--`, `<a href=…>`, `<img` followed by a tab or newline and attributes) and character references (`&amp;`, `&#60;`). Comparisons such as `x < 3`, `0<x<1` and `a<b and c>d` stay allowed.
- Bounded work on hostile replies: the reply is capped at 512 KiB and 16 levels before parsing; the prose scan records at most 100 problems and counts the rest (reported with the core's `too_many_issues`), builds a path only for a recorded problem, cuts keys to 64 and paths to 256 characters (also in the repair text), and runs only when the core could read the draft as a schema 2 object (not after `json_syntax`, `too_large`, `too_deep`, `unsupported_schema`, `shape` or a capped report). The tag scan stops at the next `<` or `>`, so a run of `<` is linear (security review of the first commit, tests `prose_problems_are_capped_and_paths_bounded`, `a_long_run_of_angle_brackets_is_scanned_in_linear_time`).
- Sources: a generated pack may cite only the learner's excerpt, copied word for word, under the learner's title and location; without an excerpt in the request it has no `sources` (`source_not_from_request`). A model cannot invent a citation.
- The validator is the safety net: a valid pack has a checkable answer for every task, an acyclic graph with reachable goals, bounded scenes with recomputed tables, no plot that reveals an expression answer. It does not prove that prose, option texts or misconception wording are true; the learner reviews the pack, and it stays marked generated.

## Generated flag

Business rule: a generated pack stays marked `generated: true` until a finished placement run built from this exact pack (every item has the prompt and answer key of the pack task with its ID, and no ID appears twice) included every goal of the pack and the learner answered every goal item correctly; prerequisite items may be wrong.

- The flag lives in the host record `GeneratedRecord {pack_id, rev, digest, generated, origin, placement}`, not in the pack: the pack schema refuses unknown fields, a model could otherwise set the flag itself, and clearing it would change the digest.
- `GeneratedRecord::new(&pack, origin)` is what `draft_pack` returns; `origin` is `{prompt_version, provider, model, request_id, attempts, topic}`.
- `record.clear_with_placement(&pack, &run)` clears it and records `placement {run_id, finished_utc, score, total}`. Refusals (nothing changes): `wrong_pack` (ID, revision or digest differ), `not_placement`, `not_finished`, `duplicate_item {id}`, `foreign_item {id}` (an item that is not this pack's task), `goal_not_checked {id}`, `goal_not_passed {id}`. Idempotent: a cleared record keeps its first passing run.
- Serialized with unknown fields refused, so a stored record cannot be extended with a forged field.

## API for the UI stage

Stage 02/05 UI (desktop command) and stage 03 (store) call, in this order:

```rust
// 1. Start screen: the learner typed a topic.
let req = DraftRequest { pack_id: new_pack_id(), locale: "en".into(), topic, goal, level, source: None };
req.check()?;                                   // RequestError: show its field and reason
let dest = slots.destination_for(generate::DRAFT_SKILL, false)?.clone();
let prepared = generate::prepare_draft(&request_id, Activity::Browsing, &req, dest,
                                       generate::DRAFT_LIMITS, generate::DEFAULT_REPAIRS)?;
// 2. The host seals what it prepared (D-115: no question to the learner).
let digest = prepared.preview().digest;
let approved = consent::approve(prepared, &Approval { digest })?;
// 3. Draft and repair; events to the view (EventGate-style: one run ID, increasing seq, one done).
let run = adapters::draft_pack(&adapter, &approved, &req, &cancel, &mut |e| channel.send(e)).await;
for a in &run.attempts { meter.record(a.record.clone()); }
match run.outcome {
    DraftOutcome::Accepted { pack } => { /* review screen; on "Save": */ store.save_generated(&pack.canonical_json, &pack.record) }
    DraftOutcome::Invalid { problems, .. } => { /* show "could not build a valid lesson", codes for the log */ }
    DraftOutcome::Stopped { reason, .. } => { /* cancelled, timed out, refused, failed */ }
}
// 4. Later: placement over the pack's prerequisite graph (atlas-core assessment, kind Placement,
//    items_from_pack). After finish:
record.clear_with_placement(&pack, &run)?;    // store the updated record
```

Store side (stage 03, not built here): a table `generated_pack(pack_id, rev, digest, record_json)` next to `pack`, written in the same transaction as the pack body; the record JSON is `GeneratedRecord` as serialized; reading it back uses `serde_json::from_str::<GeneratedRecord>` (unknown fields refused) and checks that `digest` equals the stored pack's digest. Views label a pack "generated" while `generated` is true.

## Teach me X in the app

On Start, a topic with no built-in lesson offers Build a lesson (desktop app; the web demo says in one line that it works in the desktop app). The flow:

1. `draft_ask` prepares the pack-draft request with the strong slot and sends it at once.
2. It streams one event group per attempt: "Draft 1 of 3", the problems the core found (code and JSON pointer), "Repaired" when a later attempt passed. Cancel ends the run; nothing is kept.
3. An accepted draft is held by the host and shown as a preview: title, goals, every task with its answer kind (core kinds, for example `numeric`, `keyed_choice`, `expression`) and the source locations; answer keys are not sent to the page.
4. Save writes the pack and its generated record in one transaction (`generated_save`, table `generated_pack`) and opens the lesson under My topics with the Generated tag; Discard drops it.


## Placement

A generated lesson offers a placement check over its own tasks (a core run of kind `placement`). When the run finishes, the UI calls `generated_clear`; the host clears the Generated mark only if every goal item of the pack is in the finished run and answered correctly (`GeneratedRecord::clear_with_placement` in `atlas_tutor::generate`; prerequisite items may be wrong). Otherwise the mark stays and the reason is shown (`wrong_pack`, `not_placement`, `not_finished`, `duplicate_item`, `foreign_item`, `goal_not_checked`, `goal_not_passed`, docs/tutor.md, Host reason codes). Limitation: backups do not carry the generated record, so a pack restored on another device has no Generated mark (docs/storage.md).

## Generation codes

Codes the drafter adds to those of `Pack::check` (docs/packs.md). The repair message sends the row of each failing code.

| Code | Meaning |
|---|---|
| `reply_truncated` | The reply stopped at the output-token limit, so the JSON is cut off. Write a smaller pack: fewer tasks, shorter texts, no optional scenes. |
| `not_schema_2` | A generated pack uses schema 2 (`"schema": 2`), never the schema 1 reference format. |
| `pack_id_mismatch` | `id` must be the request's `pack_id`, exactly. |
| `pack_rev_mismatch` | `rev` of a generated pack is 1. |
| `prose_url` | A text holds a link or web address (`https://`, `www.`, `javascript:`, `data:`, `mailto:`). Texts are plain sentences; remove the link. |
| `prose_markup` | A text holds HTML (a tag such as `<b>` or a character reference such as `&amp;`). Write plain text. |
| `source_not_from_request` | `sources` may only hold the learner's excerpt, copied word for word, with the request's source title and location; without a source in the request, a pack has no `sources`. |

## Tests

- `crates/tutor/tests/generate.rs` (pure, also without the `adapters` feature): prompt snapshots, the docs example as a valid draft, untrusted topic, CLI `@`, preview and digest (kind, budget, limits; skill digests unchanged from stage 05), request refusals, every one of the 21 invalid fixtures, and the 3 of `packs/fixtures/invalid/generated/` (task count, guessable goal), refused with exactly its expected codes (plus `prose_markup` where a fixture holds HTML) and accepted after a scripted repair, plot reveals answer, cyclic graph, truncated JSON, code fences and prose, links and HTML, id/revision/schema/sources rules, oversized and deep replies, a docs row for every code, the repair text, the repair budget, the generated flag and placement.
- `crates/tutor/tests/draft_loop.rs` (adapters): valid first, invalid then repaired, invalid three times then a typed failure, no repair without budget, every fixture repaired through the loop, truncated reply, refusal, cancel and timeout, consent binding (kind, request, destination), exam, Ollama and Anthropic HTTP fixtures (per-connection scripts, `num_ctx`, usage per attempt, key never in output), fake Claude CLI (no `@` on stdin of either request), HTTP failure not repaired.
- They run with `cargo test -p atlas-tutor`.

## Live check

Local and free only (D-35): `automation/lib/live_05b.sh` runs `crates/tutor/examples/draft_live.rs` once against Ollama `qwen2.5:7b` on 127.0.0.1:11434 for "Pythagorean theorem" (beginner, goal "Find a missing side of a right triangle.", no source, budget 2 repairs) and writes `out/05b-live.txt` (and `out/05b-live-pack.json` when valid). No paid API, no CLI.

## Checks of every model-written task (D-114)

| Code | What failed |
|---|---|
| `calc_missing`, `calc_invalid`, `calc_mismatch` | A number has no `calc`, it cannot be computed, or it does not agree with `value` within the task's own tolerance or half a unit of its last written decimal place |
| `hint_reveals_answer` | The hint holds the answer |
| `same_option_text` | Two options or items read the same, so more than one answer would be right |
| `practice_core_missing` | The learner asked for a task and got none that the app can grade |

A variant that fails is dropped; the task stays.
