# Atlas · application architecture

**Decision record 01 · implementation target for the first local release**

Atlas is a local learning workspace. A learner can move from a question to a manipulable model, submit an attempt and later solve a related problem independently. The approved English interaction reference is Atlas-Next.html. The delivered HTML and test fixtures run today. The Rust packages below describe the implementation to build.

## 1. System boundary

Use Rust for the native application, domain, UI logic and computation. Compile Leptos CSR to WebAssembly using Trunk. Tauri 2 hosts the UI in the system WebView. HTML, CSS and generated WASM bindings remain part of the rendering stack. Avoid a separate Node process, bundled Python, third-party CDN and local HTTP daemon in the installed app. Python and JavaScript tooling in this package serve the reference build and tests only.

```mermaid
flowchart TD
    View["Leptos views"] --> Port["Workspace port"]
    View --> Scene["Pure Rust scene math"]
    Port --> Demo["Web demo adapter"]
    Port --> IPC["Tauri commands"]
    IPC --> Service["Application service"]
    Service --> Domain["Learning state and grading"]
    Service --> Store["SQLite writer"]
    Service --> Router["Skill router and policy"]
    Router --> Provider["Optional model adapter"]
    Router --> Domain
    Domain --> Scene
```

One UI has two explicit build targets. The static demo uses a browser store and scripts, an offline badge and no secret fields. Desktop uses native commands, SQLite and an optional provider. A missing native bridge must display a recoverable error. Silently switching to demo data would make a successful save ambiguous. An automated packaging test must demonstrate that the installed binary actually crosses the native boundary.

## 2. Source map and dependency rules

| Path to create | Responsibility | Must stay outside |
|---|---|---|
| Cargo.toml, Cargo.lock | Workspace dependencies, profiles and exact versions | Provider credentials |
| flake.nix, flake.lock | Reproducible development shell for NixOS | Host configuration changes |
| crates/core/src/model.rs | Typed IDs, immutable snapshots, revisions, mode, evidence | Clock reads, networking, random globals |
| crates/core/src/pack.rs | Pack schema, limits, dependency graph, variant seeds | Filesystem access |
| crates/core/src/scene/ | Parameter domains, geometry, sample tables, labels | DOM, drawing context |
| crates/core/src/session.rs | State machine, attempt semantics, answer eligibility | SQLite and Tauri |
| crates/core/src/assessment.rs | Checked templates, scoring, answer-free view models | LLM grading |
| crates/core/src/plan.rs | Prerequisite ordering, time allocation, proposal diff | Implicit plan mutation |
| crates/core/src/skills/ | Registry, routing rules and typed output validation | Prompt-based access control |
| crates/core/src/port.rs | Serializable command, event and error types | Native handles |
| desktop/src/commands/ | Tauri input validation, window identity and dispatch | Long-running work on the UI thread |
| desktop/src/service/ | Transactions, cancellation, queue policy, review scheduler | Direct view manipulation |
| desktop/src/store/ | SQL migrations, backup and one bounded writer | Exposed raw SQL commands |
| desktop/src/tutor/ | Prompt assembly, adapters, consent and transport limits | Direct student-record writes |
| ui/src/bridge/ | WASM bindings, demo implementation, typed subscriptions | Domain-specific business rules |
| ui/src/views/ | Lesson, plan, practice, lab, library, skills, settings | Raw networking and credentials |
| ui/src/components/ | Shell, thread tree, composer, scene host, dialogs, tables | Duplicate stores of record |
| ui/public/ | Licensed fonts, icons and static assets | Remote dependencies |
| packs/ | Versioned lessons and translations | Executable plugins |
| xtask/ | Test profiles, build chores, release measurements | Runtime dependency graph |

Cargo packages atlas-core and atlas-desktop are names consumed by the bundled gates. Keep atlas-ui separate and compile it for wasm32-unknown-unknown. Start with one core crate, one UI and one native host. Split a crate only when independently tested ownership, platform requirements or compile cost justify it. The core is shared source. WASM previews a result, while the native service recomputes graded results from the stored task and submitted parameters.

## 3. Application state

A workspace owns subjects and threads. A thread owns messages, drafts, notes, scene state and a pointer to a learning session. A session binds one immutable package revision, task, mode and seed. Attempts are facts captured at submission. An assessment run additionally owns its item order, cursor and pending answer. The current plan is versioned independently. Revising a plan never edits historical attempts.

| State transition | Required action | Failure behavior |
|---|---|---|
| Open → ready | Resolve the exact pack and hydrate the last snapshot | Offer repair or export if the revision is missing |
| Ready → editing | Change local parameters and queue a sequenced draft | Keep unsaved state visible |
| Editing → checking | Freeze the submitted state, assistance count and client event ID | Ignore double submission |
| Checking → retry or solved | Recompute, commit attempt and review update together | Return the same event on retry |
| Solved → next | Resolve the next unfinished item from the active plan | Show completion or choose another path |
| Exam → interrupted → resumed | Persist order, cursor and partial input | Resume the same variant without new hints |
| Plan draft → active | Compare base revision and apply only after explicit acceptance | Show conflict and preserve both choices |

Use monotonic draft sequence numbers and immutable attachment snapshots. Do not send one IPC call per pointer movement. Paint from local signals. Flush drafts after 300 ms of inactivity, on topic change and before controlled close. Persist the exam cursor immediately on submit. On unsafe shutdown recover the latest committed version and disclose any pending loss.

## 4. Port contract

Use one request ID per operation, one session ID per active learning context and a revision for any mutable object. Use opaque IDs in memory and JSON. In Rust, represent commands and events with tagged enums. The wire version is 1. All transport payloads have limits. Validate in the host even when the UI has already checked them.

| Command | Minimum input | Output |
|---|---|---|
| bootstrap | locale, wire version | capabilities, current thread, due count, migration status |
| thread_list / thread_open | cursor and filter, or thread ID | bounded summaries or hydrated session |
| session_begin | thread, pack, rev, task, mode | session ID, public task, controls, scene |
| draft_save | thread, session, seq, patch | saved sequence or conflict |
| hint_request | session, scene revision, level | hint and recorded assistance |
| attempt_submit | session, client event, answer snapshot | verdict, receipt, next action |
| plan_preview / plan_apply | constraints or proposal and base revision | proposal diff or committed revision |
| tutor_preview | session, question, attachment | exact context and destination for review |
| tutor_start / tutor_cancel | consent token and request, or request ID | ordered progress and exactly one terminal event |
| assessment_start / resume | type, topic set or run ID | public item, cursor, draft, total |
| assessment_finish | run ID and final event ID | score and reviewable explanations |
| material_import | selected bytes and media type | summary, duplicate or validation error |
| backup_preview / restore | chosen backup and digest, then confirmation | inventory diff or durable receipt |
| settings_update | whitelisted typed patch | redacted effective values |

Example command and response are in contracts/port.json. Common failures include invalid, conflict, unavailable, cancelled, timeout, storage_full and unsupported_version. Include a safe user message, retryability and a correlation ID. Never forward a stack trace, local path or key to a view. An outdated response can be stored in its original thread but cannot change the active view.

## 5. Concurrency and lifecycle

A bounded writer serializes commits. Keep SQLite and blocking computations off the Tauri event loop. Providers can stream cancellable events with increasing sequence numbers. Limit one active call per thread and one active visible scene per viewport for the first release. Backpressure coalesces display deltas. Preserve the final validated response. On navigation cancel the stream, mark its message interrupted and release listeners. Avoid orphan background tasks or recharging a request after restart.

Only the native adapter may use provider credentials. Keep a session secret in memory by default. Optional persistent storage requires a working OS secret store and separate consent. The WebView receives a provider label and capabilities. The user selects files through a narrow host operation. There is no generic shell, arbitrary filesystem or arbitrary URL interface.

## 6. Rendering

Render charts and solid projections from shared mathematical state. Derive numerical tables independently from the plot viewport. Scale by device pixel ratio capped at 2 in the first prototype. Stop when offscreen or paused and guard zero-sized canvases. Use f64 for mathematical outputs. Convert to screen coordinates at the drawing boundary. Compare discrete answers exactly, never screen pixels. See DESIGN.md for the component and geometry specifications.

## 7. Dependency and release policy

Prefer a small adapter around a measured dependency. Candidates are rusqlite for native data, serde for the port, an FSRS Rust scheduler for review, and a minimal provider client or genai after comparing size and cancellation. The current seven scenes do not require a computer algebra system, game engine or full GPU runtime. Use browser math layout only after cross-WebView tests. Record version, source, declared license, transitive weight, feature flags and fallback in docs/decisions.md before adoption.

Linux x86_64 on NixOS is the first local release target. Also produce a static web demo. Prepare Windows and macOS CI jobs without advertising native support before launch tests. Android and iOS are separate milestones. Preserve single-source math and transport abstractions across targets. See ROADMAP.md for gates and TESTING.md for evidence.
