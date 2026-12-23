# Tutor and skills: `atlas-tutor` (stage 05, adapter part)

`crates/tutor` runs the twenty skills of `reference/skills/registry.json`: it decides whether a skill may run, builds the exact request, binds it to the learner's consent, sends it to a local tutor or a model adapter, and accepts only output that passes the skill's output contract, with everything checkable recomputed by `atlas-core`. It holds no UI and no storage. The UI wiring and the consent sheet come with the stage 02/05 UI work; the storage of meter records and threads with stage 03.

Sources: reference/HARNESS.md (tutor rules, consent, contracts, limits), reference/skills/*, reference/contracts/skill-examples.json, reference/ARCHITECTURE.md §4. The `D-NN` marks in the text are numbers of design decisions.

## API

Two layers. The pure layer builds for wasm32 (`--no-default-features`, checked by the gate): no I/O, clock, threads or async. The `adapters` feature (default) adds the network and CLI adapters for the native host.

| Item | Use |
|---|---|
| `registry::Registry::builtin()`, `card(SkillId)`, `routes()`, `payload_keys(SkillId)` | The registry compiled in from `reference/skills/` (unknown fields refused). |
| `registry::{SkillId, OutputType, InstructionOverride}` | Twenty skill IDs and output types; an editable instruction (`check()`, `diff()` against the card), D-64. |
| `policy::{Activity, authorize}` | `Activity::Browsing`, `Task(Mode)`, `Assessment`. `authorize` refuses every skill in solo, review, exam and during an assessment. |
| `context::{SkillContext, ContextData, Hidden}` | What the request may carry (`data`, sent) and what only the core sees (`hidden`: answers, verified steps, core audit findings). |
| `local::{local_support, run}` | The deterministic local tutor. |
| `consent::{prepare, approve, Approval, PreparedRequest, ApprovedRequest, Preview, Destination, ProviderKind, Limits, check_destination}` | Building, previewing, approving and checking a request. |
| `contract::{validate, ValidatedOutput, ContractError, Verification}` | Output contracts. |
| `slots::{ModelSlots, Slot, slot_for, network_label, NetworkLabel}` | Strong, cheap and vision slots; the label next to each help button. |
| `meter::{Usage, Cost, estimate, Meter, MeterRecord, PRICE_TABLE_DATE, PRICE_TABLE_SOURCE}` | Tokens and cost. |
| `secret::{Secret, SecretStore, MemoryStore, redact}` | Keys in memory; the store seam. |
| `adapters::{Adapter, run, Cancel, TutorEvent, EventBody, Outcome, RunResult, EventGate}` | Sending, streaming, cancelling, the view-side gate. |
| `adapters::{AnthropicAdapter, OpenAiAdapter, OllamaAdapter, CliAdapter, CliKind, find_in_path}` | The six adapters. |
| `generate::{DraftRequest, prepare_draft, check_reply, repair_request, GeneratedRecord}`, `adapters::{draft_pack, DraftRun, DraftOutcome, DraftEvent}`, `consent::RequestKind` | Stage 05b: "Teach me X" pack drafting with a bounded repair loop and the generated flag; see docs/generation.md. |

A desktop command for the UI (stage 02/05 UI, not in this crate) is expected to look like:

```rust
// 1. Preview: nothing leaves the device.
let dest = slots.destination_for(skill, has_image)?.clone();
let prepared = prepare(&registry, &request_id, skill, activity, &ctx, dest, Limits::ORDINARY, override_.as_ref())?;
let preview = prepared.preview(); // to the consent sheet: destination, data path, limits, exact texts, digest
// 2. The learner approves the digest shown (or edits the text: with_user_text gives a new digest).
let approved = approve(prepared, &Approval { digest })?;
// 3. Send with the adapter for that destination; events go to the view through EventGate.
let result = run(&adapter, &approved, &ctx, &cancel, &mut |e| channel.send(e)).await;
meter.record(result.record.clone()); // the log line; no payload text
```

Skill content and prompts work against `registry`, `contract` and `local`: a new or changed card is picked up by `Registry::builtin()`, and every output type has a typed payload and checks in `contract/types.rs`. The pack drafter itself is the `generate` module (docs/generation.md): it runs under the `lesson` skill with request kind `pack_draft`, whose digest also covers the approved repair budget; skill requests keep the stage 05 digest form.

## Lifecycle

1. `authorize(skill, activity)`: blocked before any context is built (exam, solo, review, assessment).
2. `local_support(skill)`: the local tutor answers when it can (no network).
3. `slots.destination_for(skill, has_image)`: the slot's destination, or `Unbound` (never another provider).
4. `prepare(...)`: checks the destination, the request ID and the instruction override; builds `Payload { system, user }` (system: card instruction or override, the card's check, the contract, a JSON shape, the untrusted-data warning; user: `ContextData` as JSON) and its digest.
5. `preview()` to the consent sheet; `approve(prepared, &Approval)` recomputes the digest and compares it.
6. `run(adapter, approved, ctx, cancel, emit)`: `check_destination` against the adapter's actual destination, then streaming under the limits; deltas are draft text only; the whole reply is validated; exactly one terminal `Done` event; a `MeterRecord`.
7. `EventGate` on the view side: only the active request, in sequence, nothing after `Done`.

## Consent

- The digest is SHA-256 over canonical JSON of `{v, request_id, skill, destination {provider, endpoint, model}, limits, payload {system, user}}`. Any change to text, destination, model or limits gives a new digest; `approve` refuses a stale approval (`DigestMismatch`).
- `check_destination` runs again at send time against the adapter that will actually send: a settings change after the preview is refused (`DestinationChanged`) and nothing is sent (fixture and fake-CLI tests).
- Destinations: `https`, or plain `http` only to a parsed loopback address (`127.0.0.0/8`, `::1`) or `localhost`; a name such as `127.evil.example.com` is remote (security review finding 1). Ollama is loopback only. A CLI destination is an absolute path to an existing file. No user info, query or fragment; IPv6 must be bracketed. A model name may not start with `-` (it would read as a CLI flag).
- `Preview.data_path` states where the data goes and, for a CLI, what the program can touch.
- Hidden context (answers, verified steps, core findings) is never serialized into the payload (test `hidden_context_never_in_the_payload`).
- For a CLI destination every `@` in the payload becomes U+FF20 (`consent::CLI_AT`) before the digest, so the preview shows exactly what is sent and a planted `@path` cannot make Claude Code or Gemini CLI attach a local file; the reply is mapped back before validation so quotes of the learner's text still match.
- A `PreparedRequest` keeps the texts as composed (with `@`) and derives the payload for its current destination from them: `with_destination` and `with_user_text` never carry U+FF20 over to an API destination (stage 05 follow-up 1). The text a learner edits in a CLI preview is read back with U+FF20 as `@`. Tests `cli_to_api_gives_back_the_at_sign_and_a_fresh_digest`, `api_cli_api_round_trip_matches_a_fresh_prepare_each_time`, `an_edit_made_for_a_cli_survives_the_move_to_an_api`: after any CLI, API, CLI, API path the payload and digest equal a fresh `prepare` for that destination.

## Output contracts

Every reply passes `contract::validate(skill, text, ctx)`: wire limits (64 KiB, depth 12) before parsing, one optional ```json fence, the envelope `{type, payload, references}` with the skill's output type, a typed payload per type (`deny_unknown_fields`), text rules (no markup, code, URLs or control characters; 2000 characters per field, 50 items per array), references only to IDs in the context. Then the core recomputes what it can, so a model can never mark a wrong answer right:

| Type | Recomputed or checked by the core |
|---|---|
| `diagnosis` | Status from the recorded attempts; a skipped prerequisite stays unknown. |
| `curriculum`, `plan_patch` | Prerequisite order, minute sums, the reserve from `plan::budget`, completed nodes kept, `base_version`. |
| `tutor_turn`, `hint` | One question; no hidden answer; the next hint level only; a solution only after an attempt and a request. |
| `feedback` | `first_mismatch` from the core's verified steps. |
| `rubric_feedback`, `source_map` | Quotes are exact substrings; pages inside the excerpt. |
| `scene_plan`, `scene_2d`, `scene_3d`, `timeline`, `experiment` | Allowed kinds and parameters, checkpoints via `SceneState::output_at`, solids via `solid::measure`, keyframes, units and trials. |
| `exercise_spec`, `exam_blueprint`, `review_set` | Templates from the context, coverage of objectives, the due prefix. |
| `audit_report` | Every core finding listed with at least the core's severity; final severity is the maximum. |
| `translation` | Three terms; numbers a subset of the material's numbers. |
| `lesson`, `project_brief` | Prose: marked `UnverifiedProse`. |

Tests per skill (`tests/skills.rs`): valid output accepted, invalid output refused with the expected error, unavailable handler, exam restriction (locally and in `prepare`), route payload keys, hidden context never sent.

## Local tutor

`local::run(skill, activity, ctx)` builds outputs from templates and core computations and validates them through the same contracts. Available for 15 skills when the context carries what they need (for example `simulation` needs a scene). Unavailable, with the reason shown: `lesson`, `adapt`, `teachback`, `transfer`, `language` (they need a model).

## Adapters

One trait, `Adapter { destination(); send(req, collector) }`, with streaming into a `Collector` (byte cap, first-output flag). Dropping the future aborts: the HTTP connection closes, the CLI's process group is killed.

| Adapter | Endpoint and protocol | Checked (2026-12-16) |
|---|---|---|
| `AnthropicAdapter` | `POST {base}/v1/messages`, SSE; `x-api-key`, `anthropic-version: 2026-10-21`; `stop_reason: refusal`. | Claude API reference (claude-api skill bundled with Claude Code 2.1.337, platform docs). |
| `OpenAiAdapter` | `POST {base}/chat/completions`, SSE `data:` chunks, `stream_options.include_usage`, `[DONE]`; `delta.refusal`; `max_completion_tokens` for api.openai.com, `max_tokens` otherwise. | Context7 `/websites/developers_openai_api` (chat streaming). |
| `OllamaAdapter` | `POST {base}/api/chat`, NDJSON, `format: json`, `options.num_predict`; usage from `prompt_eval_count`/`eval_count`. Loopback only. | Context7 `/ollama/ollama`; ollama 0.40.22 from the flake. |
| `CliAdapter(Claude)` | `claude -p --output-format stream-json --verbose --include-partial-messages --tools "" --strict-mcp-config --mcp-config {"mcpServers":{}} --safe-mode --restricted --disable-slash-commands --permission-mode dontAsk --no-session-persistence --max-turns 1 --system-prompt-file <private file> [--model M]`, user text on stdin. | `claude --help` of the installed 2.1.337; one live call. |
| `CliAdapter(Gemini)` | `gemini --output-format stream-json --extensions none --allowed-mcp-server-names atlas-no-mcp-server --approval-mode default --prompt <fixed line, empty for free chat> [--model M]`, `GEMINI_CLI_TRUST_WORKSPACE=true` (headless mode refuses an untrusted folder; the folder is the empty private one), system and user text on stdin; `GEMINI_CLI_SYSTEM_SETTINGS_PATH` to a per-request file `{"tools":{"core":[]},"mcp":{"allowed":["atlas-no-mcp-server"]},"context":{"fileName":"atlas-no-context-file.md"}}` plus the learner's auth type (system settings take precedence; an empty `tools.core` allowlist registers no built-in tool). | Context7 `/google-gemini/gemini-cli` (config.ts, settingsSchema.ts, headless docs); 2026-12-21: run as 0.42.0 from nixpkgs, not signed in. |
| `CliAdapter(Codex)` | `codex exec --json --sandbox read-only --skip-git-repo-check --ephemeral --ignore-user-config --ignore-rules -c features.shell_tool=false -c features.unified_exec=false -c features.view_image=false -c tools.view_image=false -c features.{apps,plugins,browser_use,computer_use,in_app_browser,image_generation,multi_agent}=false -c web_search="disabled" -c project_doc_max_bytes=0 -c project_root_markers=[] --color never [-m M] -`, prompt on stdin. | Context7 `/openai/codex` (exec/src/cli.rs, features/src/lib.rs, exec_events.rs); 2026-12-21: run as 0.146.0 from nixpkgs, not signed in. |
| `CliAdapter(Custom)` | `<program> <fixed arguments>` exactly as the learner entered them; system and user text on stdin, plain UTF-8 text on stdout (terminal escapes removed). The model field is only a label. Atlas cannot turn this program's tools off. | Fake programs only (`custom_cli_*`). |

CLI process rules (D-31): the program is started directly with an argument list (no shell; test `arguments_pass_without_a_shell`), in a private empty working directory (mode 0700, under `XDG_RUNTIME_DIR` when set, else the system temp directory) removed afterwards, with `env_clear` plus an allowlist (`HOME`, `PATH`, `USER`, `LOGNAME`, `LANG`, `LC_*`, `XDG_*`, TLS certificate variables, and `CLAUDE_CONFIG_DIR` for Claude Code); parent API keys and tokens are never inherited, a key the learner enters for a CLI is passed to that child only (`with_secret_env`). stdout is read as JSON lines under a 2 MiB cap, stderr (16 KiB) is used only to classify the failure (`cli_not_authenticated`, `cli_rate_limited`, `cli_bad_args`, `network_unreachable`, else `cli_failed`) and is never shown or logged. The child runs in its own process group; cancel, timeout, a protocol error or drop kills the group (test `timeout_kills_the_process_group`).

Isolated homes: Gemini CLI gets `HOME` and `GEMINI_CLI_HOME` pointing at a second private directory whose `.gemini/` holds only links to `oauth_creds.json` and `google_accounts.json`; the one value carried over from the learner's settings is `security.auth.selectedType`, written into the system settings file together with `context.fileName` set to a name that never exists. Codex gets `HOME` pointing at a private directory and `CODEX_HOME` at its `.codex/`, holding only a link to `auth.json` (so `~/.agents/skills` and other home-level files are not visible either). Each call gets one private root (0700): `work/` (the empty working directory), `cfg/` (the isolated home), and empty `.env` and `.gemini/.env` files in the root, so an upward search for `.env` from the working directory stops inside the private tree even when the root sits in the shared system temp directory (no `XDG_RUNTIME_DIR`); test `upward_env_search_stops_inside_the_private_tree` plants a `.env` in the parent. The root also holds an empty `.git` file, and Codex runs with `project_doc_max_bytes=0` and `project_root_markers=[]`, so no `AGENTS.md` or project config above the working directory is loaded (test `codex_project_root_and_docs_stay_inside_the_private_tree` plants a checkout and `AGENTS.md` in the parent; keys from `codex-rs/core/src/agents_md.rs` and `config/src/loader`, not checked on an installed Codex). So no user settings, global `GEMINI.md`/`AGENTS.md`, `.env`, hooks, extensions or MCP servers are loaded, and nothing outside the consent preview is sent (tests `gemini_home_is_isolated_with_sign_in_only`, `codex_home_is_isolated_with_sign_in_only`). The links keep token refreshes in the original files (if a CLI replaces the file by rename, the refresh lands in the temporary copy and the learner may have to sign in again: to be checked with an installed version). Claude Code keeps its own config directory; `--safe-mode --restricted` turn off CLAUDE.md, memory, skills, plugins, hooks, MCP and settings files (checked on the installed 2.1.337).

Tool events fail closed: a Claude `tool_use` (or any non-text block), a Gemini `tool_use`/`tool_result` event, or a Codex item other than `reasoning`, `agent_message`, `todo_list` and `error` (command, file change, MCP call, web search, or a type added later) ends the request with `AdapterError::ToolUse` and kills the process group at once (tests `*_tool_use_fails_closed`, `codex_tool_call_fails_closed`). This also covers a flag or settings key that an installed version ignores: the tool call itself is refused.

Free chat (`RequestKind::FreeChat`, `crate::chat`, `adapters::chat_run`): the reply is Markdown and is streamed as it arrives, so no adapter adds an instruction to reply with JSON (`adapters::chat_stream` is the same with visuals and events, see Free chat; Gemini CLI gets an empty `--prompt`, Ollama no `format: json`). Gemini CLI, Codex and a custom CLI have no separate system channel: stdin then holds `# Instructions` and `# Conversation` sections. Codex messages are separated by a blank line. What arrived before a failure or a cancel is kept in `ChatOutcome::Stopped.partial_text`.

Codex reports lost connections as `error` events and goes on ("Reconnecting... 2/5"); they do not end the request, except a second sign-in error, which no retry can fix.

Custom CLI: the program must be an absolute path to a file and never a command shell or a launcher (`sh`, `bash`, `env`, ...), also not through a link; at most 32 fixed arguments. Path and arguments are part of the destination, so both are in the preview and the digest.

A CLI is offered when its program is found in `PATH` (`cli_not_installed` otherwise); `tutor_test` tells whether it runs and is signed in. The runs of 2026-12-21 checked flags, event streams and error texts of Gemini CLI and Codex without a sign-in; a full reply from them is still open.

HTTP rules: one `reqwest` client per adapter with redirects off (a redirect is an error and is not followed), no proxy (a proxy would be an unapproved destination), rustls with the ring provider, a 10 s connect timeout; response bodies capped at 2 MiB, one line or SSE event at 256 KiB; the body of a failed request is never read (it may echo the request). Mismatched IDs (Anthropic message id, OpenAI chunk id, Ollama model, Claude/Gemini session id, Codex thread id) end the request.

Streams are split by `LineSplitter`: one line is at most 256 KiB whether it arrives over many chunks or whole inside one chunk, and a chunk is split in one pass (cursor based, linear: 200 000 short lines in one chunk take milliseconds; tests `an_over_long_complete_line_inside_one_chunk_is_refused`, `two_hundred_thousand_short_lines_in_one_chunk_split_in_linear_time`). Every token or byte sum is saturating (`Usage::total_input`, `Meter::totals`, `estimate`, the collector's byte cap): a hostile or corrupt count cannot wrap (test `token_sums_saturate_instead_of_wrapping`).

Errors are fixed strings (`AdapterError`): no provider text, header or stderr ever reaches an error, the event stream or the meter (canary tests and the gate's leak scan). Each error has a stable reason code (see Reason codes); `redact` masks a bearer token or a bare JWT through all its dots to the next whitespace (test `a_jwt_is_consumed_through_its_dots`).

On every platform (D-108):

- **Finding programs.** An app started from an icon has a short `PATH`, so the login shell is asked once in the background (`$SHELL -l -c env`, 3 s limit, only the value of the last `PATH=` line is kept, nothing is logged). The search uses the process `PATH`, then that one, then the usual folders that exist (Homebrew, `/usr/local/bin`, `~/.local/bin`, Volta, nvm; on Windows `%APPDATA%\npm` and `%USERPROFILE%\.local\bin`). The folder of the found program goes first in the child's `PATH`, so a Node script finds its Node.
- **Windows.** `.exe`, `.com` and npm's `.cmd` are looked for by `PATHEXT`. A `.cmd` is never run, since `cmd.exe` would read arguments as commands: the shim is parsed and its target (`node.exe` with the script, or the `.exe`) is started; any other batch file is refused (`cli_not_installed`, for a custom CLI `destination_shell`). The allowlist adds the profile, temp and system variables Node needs.
- **Ending the tree.** Unix: the process group, with `kill` from `PATH`. Windows: a Job Object (`process-wrap`), so helpers of the CLI end too.
- **Sign-in files** of the isolated Codex and Gemini homes are symlinks on Unix. On Windows they are hard links or copies; a refreshed token is written back after the run, only when it is whole and nobody signed in meanwhile.

Residual risks (the consent data path states the first three in plain words):

- A CLI is a program running as the learner, not a sandbox. It still reads its own sign-in files, Claude Code also its managed (admin) settings and its config directory, and every CLI can read anything the learner's account can if it chooses to; the adapter relies on the CLI honouring its flags. A real OS sandbox (bubblewrap or similar, home not mounted) is not built.
- The Gemini and Codex flags were accepted by 0.42.0 and 0.146.0, but that every tool is really off was not seen in a signed-in run. An older version that ignores an unknown key keeps its tools; the fail-closed rule then refuses the first tool event, but a tool may already have run by the time its event is printed.
- Claude Code's own `@file` handling was not reproduced raw; the payload never contains `@` for a CLI, and the live call with a planted mention did not read the canary file.
- Linked sign-in files: a CLI that replaces its token file by rename leaves the refreshed token in the temporary copy, and the learner may have to sign in again (unchecked for Gemini and Codex).
- Model output is untrusted text; the contracts refuse what does not fit, but `lesson` and `project_brief` prose is shown as unverified prose only.

## Limits

`Limits::ORDINARY`: 20 s to first output, 60 s total, 400 output tokens, 64 KiB reply. Pack drafts use `generate::DRAFT_LIMITS` (120 s, 600 s, 8000 tokens, 512 KiB); the Ollama adapter then asks for a larger `num_ctx` when the prompt and output budget would not fit the 4096-token default. `Limits::EXTENDED` (a curriculum, an audit): 30 s, 180 s, 4000 tokens. Limits are part of the digest. The API adapters pass the token limit to the provider; the CLIs have no output-token flag, so for them only the byte cap and the time limits apply (the live Claude Code call reported 448 output tokens). A timeout or cancel ends the run at once with `TimedOut { limit }` or `Cancelled`; late data never reaches the view.

## Model slots

`ModelSlots { strong, cheap, vision }`, bound by the learner. `slot_for` sends diagnosis, curriculum, lessons, scenes, exams, transfer, sources and audit to strong; tutoring, hints, feedback, review, teachback and language to cheap; anything with an image to vision. An unbound slot is `SlotError::Unbound`: the request falls back to the local tutor or is unavailable, never to another provider. `network_label` gives the label next to the help button: on device, this computer (loopback), leaves the device (with the data path), or unavailable.

## Cost meter

`Usage` comes only from provider usage fields (Anthropic `message_start`/`message_delta`, OpenAI `usage`, Ollama `prompt_eval_count`/`eval_count`, Claude CLI `result.usage`, Gemini `result.stats`, Codex `turn.completed.usage`). `estimate` gives a dollar figure only for the official Anthropic endpoint and a model in `PRICES` (table dated `PRICE_TABLE_DATE` = 2026-12-22, source `PRICE_TABLE_SOURCE`, including the long-context tier); Ollama is `Local`; CLI subscriptions, custom endpoints, unknown models and missing usage are `Unknown { reason }`, never zero. `Meter::totals` shows unknown-cost requests next to the sum. A `MeterRecord` (request ID, skill, provider, model, outcome, duration, usage, cost) is the only log line; it holds no payload text. Adapters hand each usage figure to the `Collector` as it arrives (`Collector::report_usage`, a later figure replaces an earlier one of the same kind), so a request that then fails, is cancelled or times out keeps the tokens the provider had already reported, in `RunResult.record` and in each `DraftAttempt.record`. The cost is estimated from that partial usage where the table allows (official endpoint, listed model, both input and output reported), otherwise unknown (`no_usage` when a figure is missing); nothing is made up for what was not reported (tests `usage_then_cancel_keeps_the_reported_usage`, `usage_then_malformed_keeps_the_reported_usage`, `usage_then_timeout_and_a_later_figure_replaces_an_earlier_one`, `usage_reported_before_a_cancel_or_a_failure_is_kept_per_attempt`).

## Credentials

Keys live in memory only (D-32): `Secret` zeroes its bytes on drop, prints as `Secret(***)`, and is put into a header marked sensitive. `SecretStore` is the seam for an optional OS keyring later (`MemoryStore` is the default and reports `persistent() == false`); a keyring implementation is out of scope here. `redact` masks known secrets and key shapes in any text that might be shown. Keys are never read from files in the repository, never logged, and the tests plant canaries that the gate's leak scan looks for in every test log.

## Live checks

`automation/lib/live_05.sh` (not part of the gate) runs one tiny hint request per available adapter with `crates/tutor/examples/live.rs` and writes the redacted record to `out/provider-tests.txt`, with a `run` or `not run` line for every adapter. The request carries a planted `@<file>` mention with a canary file; the record says whether its content came back.

Results of 2026-12-16:

| Adapter | Run | Result | Cost |
|---|---|---|---|
| Anthropic API | not run | no `ANTHROPIC_API_KEY` in the environment | USD 0 |
| OpenAI-compatible | run, against Ollama's `/v1` on loopback (no remote endpoint or key configured) | streamed; the reply was refused by the contract (the model wrote `\(` inside a JSON string, invalid JSON): the contract did its job | local |
| Ollama (`qwen2.5:7b`, CPU) | run | valid hint, level `attention`, 294 in / 38 out tokens, 15 s | local |
| Claude Code CLI 2.1.337 (`haiku`) | run | valid hint, level `attention`, 4.3 s, file canary not read | unknown (subscription) |
| Gemini CLI | not run | not installed | none |
| Codex CLI | not run | not installed | none |

## Ollama

The flake's dev shell provides `ollama` (0.40.22, CPU build). One model is pulled by hand into `~/.ollama` (outside the repository): `qwen2.5:7b` (7.6B parameters, Q4_K_M, 4.7 GB). To repeat the live check:

```fish
env -u LD_LIBRARY_PATH OLLAMA_HOST=127.0.0.1:11434 nix develop -c ollama serve &
env -u LD_LIBRARY_PATH nix develop -c ollama pull qwen2.5:7b
env -u LD_LIBRARY_PATH nix develop -c bash automation/lib/live_05.sh
```

Remove the model with `ollama rm qwen2.5:7b`. Ollama binds to loopback only; the adapter refuses any other host.

## Host commands

The desktop host wraps the tutor in 26 commands (23, plus the three conversation commands below) (`desktop/src/tutor/`; the full table with requests and replies is in docs/storage.md, Commands). MVP v2 adds the two provider commands and the three chat commands below. Each is in `desktop/build.rs`, in the `main` capability as `allow-<command>` and in `generate_handler!`; gate 03 checks the three stay in sync.

- Settings: `tutor_config_get`, `tutor_provider_save`, `tutor_provider_remove`, `tutor_slots_set`, `tutor_test` (lists models or runs `--version`; no learner text is sent), `tutor_skills_get`, `tutor_instruction_set`. Profiles, slots, skill switches and instruction overrides persist in `tutor_setting` (migration 5); keys never do.
- Keys: `tutor_key_set`, `tutor_key_clear`, `tutor_keyring_set` (see Keys and keyring).
- A request: `tutor_ask` builds the task context on the host from the session and the pack (`atlas_tutor::task_context`, answers never included) and returns one of three routes: `local` (no slot bound, or the skill is local only: the deterministic local tutor answers at once, nothing leaves), `consent` (a `PreparedRequest` is held under the request ID and its `.preview()` is returned) or `unavailable` (a reason code). `tutor_run` takes the request ID and the digest the learner approved, streams `delta` and one `done` event over a Tauri channel (`onEvent`) and records the meter row; `tutor_cancel` stops a run or drops a prepared request. A held request has no expiry yet (open issue).
- Drafts: `draft_ask`, `draft_run` (events per attempt), `generated_save`, `generated_discard`, `generated_list`, `generated_clear` (docs/generation.md, Teach me X in the app).
- `pdf_import`: native open dialog, `lopdf` text extraction (docs/dependencies.md), at most 32 MiB; the text comes back for a preview and is attached only by the learner.

MVP v2 adds two commands and one policy:

- `tutor_detect_local` (no request) looks for `claude`, `codex`, `gemini` and `opencode` in `PATH`, runs `--version` of those found, and asks Ollama on this computer for its models (1.5 s). Reply `{clis: [{kind, program, path, version_ok}], ollama: {endpoint, models} | null}`. Nothing is saved and no prompt is sent.
- `tutor_active_set {provider_id}` makes a provider the active one: it is bound to the strong and cheap slots; when the learner has bound two different providers there, only the chat slot (cheap) changes. Replies the slots; `tutor_config_get` names the provider in `active`.
- A new profile fills the strong and cheap slots that are empty, so the first one works at once. An edited profile does so only when both are empty.
- `consent_policy` of a profile is `auto` (default, also for profiles stored before), `topic` or `every` (D-101). `args` are the fixed arguments of a custom CLI. Both are optional in `tutor_provider_save`: absent keeps the stored value. Free chat applies the policy (below). The skill requests and the Studio conversation still ask as before.

## Free chat (MVP v2)

The learner asks anything in a thread (D-100); the active provider (the cheap slot) answers in streamed Markdown under the `question` skill. Pure part: `crates/tutor/src/chat.rs`; runner: `adapters::chat_stream`; commands: `desktop/src/tutor/chat.rs`.

- Request: `chat_send {request_id, thread_id, topic_id?, topic_title, mode, ui_locale, message, history?, attachment?, scene_state?}` and an `onEvent` channel. The message has at most 4000 characters, `request_id` at most 62. Of the history the last 16 turns within 24 000 characters are sent. `scene_state` (`{kind, values, lens?}`) must be within the bounds of atlas-core; the prompt gets its parameters and the values the core computes for them. Limits: first output 90 s, 300 s in total, 4096 output tokens, 64 KiB.
- Prompt `free-chat/2`: one text per mode (`explain`, `guided`, `solo`) and shared rules: answer in the language of the latest message (`ui_locale` when it shows none), start with the answer itself, Markdown with `$...$` and `$$...$$`.
- Lock: while the thread has an unfinished check or exam, or an open solo, review or exam task, the route is `unavailable` with a `blocked_*` code and nothing is prepared. An unfinished run elsewhere locks the chat while it was touched within the last 2 hours. The host reads this from the store, also again when a consent sheet is approved.
- Policy (D-101): `auto` sends at once; `topic` returns `needs_consent` until the learner approved once in this thread (the grant ends as in D-79: `converse_stop_topic`, another destination, 2 idle hours, closing the app); `every` always returns `needs_consent`. `chat_approve_and_send {request_id, digest}` sends exactly the previewed request.
- Events: `delta {seq, text}`, `visual {seq, at, block}` and one last `done {seq, text, visuals, truncated, provider_label, model, meter, context_summary}` or `error {seq, code, detail_key, partial_text}`. `at` is the place in the text in UTF-16 units; `text` equals the deltas in order. The text is untrusted Markdown: the view sanitizes it.
- Visuals: the model may add at most 4 fenced `atlas-visual` JSON blocks. They are taken out of the text while it streams and checked: `scene_update` only for the model on the screen and within its bounds; `function_plot` is computed by `atlas_core::expr` (201 points, a table of 9; no value and poles are gaps); `svg` is parsed strictly and rebuilt from an allowlist of shapes, text and attributes (`chat/svg.rs`; no script, style, link, image, `use`, event handler or external address; no `marker-mid`, and a marker uses no markers, since each level multiplies the drawing). A block that fails is dropped and the text goes on; a reply of broken blocks only is `malformed`.
- Stored: the learner's message as `<request_id>.q` when it is sent, the reply as `<request_id>.a` when it ends, `interrupted` with the partial text and the `code` when it stopped early, with `{mode, model_label, visuals, context_summary}` in the attachment. The same message sent again after an interrupted reply is not stored twice. Every sent request leaves one meter row.
- `chat_cancel {request_id}` closes the connection or kills the CLI's process group at once, or drops a prepared message.

## Check understanding (MVP v2, session 5)

The last turns of a topic become 1 to 3 short tasks (D-103). Pure part: `crates/tutor/src/practice/`; runners: `adapters::practice_run`, `adapters::rubric_run`; commands: `desktop/src/tutor/practice.rs`. Switch, provider and policy are those of free chat.

- Two kinds of task, never mixed up. **Core tasks** (`kind: core`) become a pack checked by `Pack::check_practice` (at most 3 tasks, answers that can be guessed are never the only goal); atlas-core grades them and a solved one enters the review schedule. **Explain tasks** are answered in the learner's own words and judged by a model: the feedback is labelled as an AI check, stored nowhere and never evidence.
- `practice_from_thread {request_id, thread_id, count}`: the host reads the turns from the store, the page only names the thread. `practice_grade_rubric {request_id, thread_id, prompt, key_points, learner_answer}` asks for feedback. Both reply with a route: `needs_consent` (preview), `unavailable` (reason code) or `finished {code, value}`. `practice_approve {request_id, digest}` sends exactly the previewed request; `chat_cancel` stops any of them.
- The reply to the page never holds the answer key of a core task. Explain steps do carry their key points and sample answer, which the card shows only after an answer.
- Prompts `micro-practice/1` and `rubric/1`. A reply that fails the checks gets one silent repair under the same approval (`practice_invalid` after that); nothing invalid is saved or shown, and nothing is saved after a cancel or for a topic deleted meanwhile. For a rubric the model only names the numbers of the matched key points; their texts and the verdict (`solid`, `partial`, `missed`) are the host's. Texts with HTML tags are refused, which also refuses code such as `Vec<T>`.
- `practice_begin {thread_id, session_id, pack_id, pack_rev, task_id}` opens a core task beside the thread's own one: it neither locks the chat nor lifts a solo lock.
- Every sent request, a repair included, leaves one meter row.
- Deleting the topic deletes its questions too, except those with a review card and those the sync knows (docs/storage.md, Deleting a thread).

## Program of a custom CLI, provider address, links

- `tutor_program_pick` shows the native open dialog and replies `{path}` or `null`. `tutor_provider_save` takes a custom CLI only with a path picked in the dialog since the last save, or with the program and the arguments the profile already has (`program_not_picked`): new arguments need a new choice too.
- `tutor_address_confirm {endpoint}` asks in a native dialog whether the conversation may go to this address and replies `true` or `false`. `tutor_provider_save` refuses an unknown address without that (`address_not_confirmed`). An address is scheme, host and port. No question for loopback, for the services Add provider names itself (`KNOWN_HOSTS` in `desktop/src/tutor/address.rs`, `https` on port 443) and for the address the profile already has. One confirmation covers one save.
- `open_link {url}` opens an address in the learner's browser or mail program: only `https` without a user name, and `mailto` with an address, a subject and a text, at most 2048 bytes. The page has no opener permission.

## Conversation commands (no screen uses them)

The three `converse_*` commands served the first Studio screen, which is gone. The host still has them, with their tests; the chat of the lesson and of a learner's own topic goes through `chat_send`. A question about sine goes to the model in the cheap slot under the `question` skill.

- Request: `converse_ask {request_id, request: {topic: "sine", angle, lens, history, message}}`. The message and each of at most 8 history turns are learner text (at most 600 characters, no control characters). The host checks the skill switch, the slot, the provider (an installed program, a key for Anthropic) and builds the prompt `studio-converse/1` (`crates/tutor/src/converse.rs`): the system text says what the tutor may do, the user text is JSON with the lesson, the picture open (lens, angle and the core's sine and cosine there), the thread and the message. Limits: first output 90 s, 150 s in total, 700 output tokens, 16 KiB. Replies: `{route: "consent", preview, network, granted}` or `{route: "unavailable", code}` (`needs_model`, `skill_off`, `cli_not_installed`, `missing_key`, ...).
- Run: `converse_run {request_id, digest, scope: "once" | "topic"}` sends exactly the approved request and checks the whole reply before it comes back: a JSON object `{text, picture}` with plain text up to 900 characters (no markup, no links), and an optional picture `{lens, start, target, marks}` with angles 0..360. Every value of sine or cosine the text states (decimals, fractions, roots) is recomputed by atlas-core; a wrong one refuses the reply (`wrong_value`). The outcome is `valid` with the reply, `invalid` with the problem codes (the text is never returned), or `stopped` with the reason. The meter row is written as for any request.
- Allow for this topic (D-79): scope `topic` records a grant for the topic; later asks return `granted: true` and the page may send without asking again. The grant ends on `converse_stop_topic`, when the destination of the slot changes, when the app closes, and after 2 hours without a learner message.

## Consent sheet

Every model request opens the consent sheet first (`ui/src/screens/lesson/ConsentSheet.svelte`), drawn only from the host's `.preview()`: destination (provider, model, endpoint and whether it stays on this computer), where the data goes, the limits (first output, total time, output tokens, reply size), the request kind (a skill, or a pack draft with its repair budget), the exact system text and user text that would be sent, and the digest. Cancel sends nothing and drops the prepared request; Allow once runs exactly that digest, and the host refuses a run whose digest or destination changed since (`consent_digest_mismatch`, `consent_destination_changed`). A draft approval covers its repairs up to the budget shown. The browser suite checks that the fixture provider receives byte for byte the text shown.

## Keys and keyring

Keys are typed in Settings › Models into a password field that is cleared on save and never filled again; the page only learns `has_key`. The host keeps keys in memory, bound to the profile's kind and endpoint origin, and forgets a key when either changes (the form says so before saving and disables Save key and Test until the change is saved). The OS keyring (`keyring` crate behind the `SecretStore` seam) is used only after its own consent sheet (D-32); without a platform keyring the switch is disabled with a one-line reason. Details and failure rules: docs/storage.md, Tutor keys and the fixture host. Keys never reach SQLite, backups, logs, errors or the DOM; the gate plants a canary key and scans all of them.

## Cost meter in the app

Each model reply ends with a meter line: tokens in and out as the provider reported them, and the cost: a dollar estimate only for the official Anthropic endpoint with a priced model, "local, no charge" for Ollama, and "cost unknown" for other OpenAI-compatible endpoints and CLIs (never a guess). Rows persist in `meter_record`, including usage reported before a cancel or a failure. Settings › Models shows the session total, the all-time total, the recent rows and the price table date; rows with unknown cost are counted apart and left out of the dollar sum.

## Windows

The Windows rules of the CLI adapters are above ("On every platform"). They are unit-tested on Linux and compile for Windows; no CLI has been run on Windows or macOS yet.

## Reason codes

Every learner-visible failure or refusal carries one stable `code` (snake_case). The UI maps each to a text with `t('tutor.reason.<code>')`; messages in the Rust errors are for logs, never for the learner. Codes come from `code()` on `Outcome`, `AdapterError` (HTTP statuses by class: 401 and 403 `http_unauthorized`, 404 `http_not_found`, 429 `http_rate_limited`, 5xx `http_server_error`, any other status `http_status`), `ConsentError`, `PrepareError`, `LocalError`, `SlotError`, `Blocked`, `DestinationError` and `DraftOutcome`; a wrapper gives the code of what it wraps. `Outcome` and `DraftOutcome` serialize it as a `code` field next to the existing fields (additive), so a streamed `done` event, a `RunResult` and a draft summary carry it. A draft maps `accepted` to `valid`, `invalid` to `draft_invalid` and `stopped` to the reason's code. A code is never reused for another meaning. MVP v2 replaced `network`, `program_exit`, `not_signed_in` and `not_installed` once by `network_unreachable`, `cli_failed`, `cli_not_authenticated` and `cli_not_installed` (older meter rows keep the old ones) and dropped `not_verified`; the test `every_reason_code_is_documented_and_unambiguous` checks that every code any variant returns is a row below, that the rows are exactly this list, and which variants share a code on purpose (`valid` for a validated output and an accepted draft, `http_unauthorized` for 401 and 403, `override_invalid` for every refused instruction override).

| code | meaning |
|---|---|
| `valid` | The output passed its contract, the drafted pack passed the core check, or a free chat reply arrived in full. |
| `invalid_output` | The reply arrived but failed the skill's output contract; the learner keeps the draft text. |
| `refused` | The provider declined to answer. |
| `cancelled` | The learner stopped the request. |
| `cli_timeout` | A CLI program did not answer within the first-output or the total limit; it was stopped. |
| `timed_out_first_output` | Nothing came back from a server within the first-output limit. |
| `timed_out_total` | A server did not finish its reply within the total time limit. |
| `consent_digest_mismatch` | The approval names another digest: the request changed after it was shown. |
| `consent_destination_changed` | The configured destination changed after approval; nothing was sent. |
| `consent_wrong_kind` | The request is of another kind than the runner expects (a skill request given to the drafter or the other way round). |
| `consent_repair_not_granted` | A repair attempt outside the budget the learner approved. |
| `http_unauthorized` | The provider answered 401 or 403: the key is wrong, missing a right or expired. |
| `http_not_found` | The provider answered 404: wrong endpoint or model name. |
| `http_rate_limited` | The provider answered 429: too many requests, try again later. |
| `http_server_error` | The provider answered with a 5xx status: a fault on its side. |
| `http_status` | The provider answered with another non-success status. |
| `redirect_refused` | The provider asked to redirect; redirects are never followed. |
| `network_unreachable` | The provider could not be reached, or the connection broke. |
| `malformed` | The provider's stream broke its protocol. |
| `mismatched_id` | The stream mixed IDs of different responses. |
| `provider_error` | The provider reported an error inside the stream. |
| `too_large` | The reply was larger than allowed. |
| `spawn_failed` | The program is there but could not be started. |
| `cli_failed` | The program exited with an error status that says no more. |
| `cli_not_installed` | The program was not found. |
| `cli_not_authenticated` | The program is not signed in; the learner signs in with it in a terminal. |
| `cli_rate_limited` | The program reported a quota, usage or rate limit. |
| `cli_bad_args` | The program refused its arguments: another version than Atlas knows. |
| `tool_use` | The program tried to use a tool although tools are off; the request ended. |
| `missing_key` | No API key is set for a provider that needs one. |
| `blocked_mode_tutor` | The task mode (solo, review, exam) allows no tutor. |
| `blocked_mode_hints` | The task mode allows no hints. |
| `blocked_assessment` | Help is locked while an assessment runs. |
| `needs_model` | The skill needs a model and its slot has none, and the local tutor cannot answer. |
| `skill_off` | The learner switched this skill off in settings. |
| `destination_bad_url` | The endpoint is not a plain http or https address. |
| `destination_insecure_remote` | Plain http is only allowed to this computer. |
| `destination_not_loopback` | An Ollama endpoint must be on this computer. |
| `destination_relative_binary` | A program path must be absolute. |
| `destination_bad_model` | The model name is not valid. |
| `destination_shell` | A command shell or a launcher cannot be used as a custom CLI. |
| `destination_bad_args` | The fixed arguments are too many, too long or have control characters, or belong to no custom CLI. |
| `override_invalid` | The edited instruction is empty, too long, has control characters or belongs to another skill. |
| `bad_request_id` | The request ID is not a valid ID. |
| `local_unavailable` | The local tutor cannot do this skill with this context. |
| `local_invalid` | The local tutor's own output failed its contract (a defect, never shown as help). |
| `request_invalid` | The request could not be built from the context. |
| `ok` | A connection test succeeded. |
| `draft_invalid` | Every attempt of a pack draft was invalid. |

## Host reason codes

The desktop host adds codes of its own for refusals that are not tutor errors. They come as the host error `tutor` with `detail.reason` (or as the plain host error code), the UI maps them with `t('tutor.reason.<code>')` like the codes above, and the 05ui gate checks that each row below has a UI line. They are kept out of the table above, which the test `every_reason_code_is_documented_and_unambiguous` holds to the crate's own list.

| code | meaning |
|---|---|
| `closed` | Only in the store: the app closed while the reply was arriving; the part received is kept and Retry asks again. |
| `practice_invalid` | The tasks failed the checks twice; nothing was saved. |
| `practice_no_conversation` | The topic has no tutor reply to ask about yet. |
| `address_not_confirmed` | The address of the provider is new and was not confirmed in the host's dialog; nothing was saved. |
| `program_not_picked` | The program of a custom CLI was not chosen in the open dialog. |
| `not_pdf` | The imported file is not a PDF. |
| `no_text` | The PDF has no text layer (for example scanned pages); nothing is imported. |
| `keyring_failed` | The keyring is on and its entry could not be removed, so a provider edit, removal or keyring switch-off changed nothing (the key in memory is still forgotten by key clear). |
| `wrong_pack` | Clearing the generated mark: the run was not taken on this pack revision. |
| `not_placement` | Clearing the generated mark: the run is not a placement check. |
| `not_finished` | Clearing the generated mark: the placement run has not finished. |
| `duplicate_item` | Clearing the generated mark: the run repeats an item. |
| `foreign_item` | Clearing the generated mark: an item is not a task of this pack. |
| `goal_not_checked` | Clearing the generated mark: a goal item was not in the run. |
| `goal_not_passed` | Clearing the generated mark: a goal item was not answered correctly. |
| `invalid` | The host refused an input value (for example a CLI program location other than the one found in PATH). |
| `unavailable` | The feature needs the desktop app (web build). |
| `internal` | An unexpected host failure; details go to the log only. |
