# Tutor and skills: `atlas-tutor` (stage 05, adapter part)

`crates/tutor` runs the twenty skills of `reference/skills/registry.json`: it decides whether a skill may run, builds the exact request, seals it (digest and destination), sends it to a local tutor or a model adapter, and accepts only output that passes the skill's output contract, with everything checkable recomputed by `atlas-core`. It holds no UI and no storage. The UI wiring comes with the stage 02/05 UI work; the storage of meter records and threads with stage 03.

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
| `consent::{prepare, approve, Approval, PreparedRequest, ApprovedRequest, Preview, Destination, ProviderKind, Limits, check_destination}` | Building, sealing and checking a request. |
| `contract::{validate, ValidatedOutput, ContractError, Verification}` | Output contracts. |
| `slots::{ModelSlots, Slot, slot_for, network_label, NetworkLabel}` | Strong, cheap and vision slots; the label next to each help button. |
| `meter::{Usage, Cost, estimate, Meter, MeterRecord, PRICE_TABLE_DATE, PRICE_TABLE_SOURCE}` | Tokens and cost. |
| `secret::{Secret, SecretStore, MemoryStore, redact}` | Keys in memory; the store seam. |
| `adapters::{Adapter, run, Cancel, TutorEvent, EventBody, Outcome, RunResult, EventGate}` | Sending, streaming, cancelling, the view-side gate. |
| `adapters::{AnthropicAdapter, OpenAiAdapter, OllamaAdapter, CliAdapter, CliKind, find_in_path}` | The six adapters. |
| `generate::{DraftRequest, prepare_draft, check_reply, repair_request, GeneratedRecord}`, `adapters::{draft_pack, DraftRun, DraftOutcome, DraftEvent}`, `consent::RequestKind` | Stage 05b: "Teach me X" pack drafting with a bounded repair loop and the generated flag; see docs/generation.md. |

A desktop command for the UI (stage 02/05 UI, not in this crate) is expected to look like:

```rust
// 1. Build the request: nothing leaves the device.
let dest = slots.destination_for(skill, has_image)?.clone();
let prepared = prepare(&registry, &request_id, skill, activity, &ctx, dest, Limits::ORDINARY, override_.as_ref())?;
let digest = prepared.digest().to_owned(); // covers destination, limits and both texts
// 2. The host seals what it has just built (D-115: nobody is asked).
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
5. No window asks the learner (D-115): the entered key or the connected program is the consent. The host seals what it has just prepared, `approve(prepared, &Approval)` with the digest of that very request, so a runner only ever takes an `ApprovedRequest`. `preview()` stays in the crate for tests and tools.
6. `run(adapter, approved, ctx, cancel, emit)`: `check_destination` against the adapter's actual destination, then streaming under the limits; deltas are draft text only; the whole reply is validated; exactly one terminal `Done` event; a `MeterRecord`.
7. `EventGate` on the view side: only the active request, in sequence, nothing after `Done`.

## Sealed requests

- Nothing is asked before sending (D-115). Every activity block (exam, review, solo task, running assessment) is checked before a request is built, a provider that needs a key is never sent to without one, and every sent request leaves a meter row.
- The digest is SHA-256 over canonical JSON of `{v, request_id, skill, destination {provider, endpoint, model}, limits, payload {system, user}}`. Any change to text, destination, model or limits gives a new digest; `approve` refuses a stale approval (`DigestMismatch`).
- `check_destination` runs again at send time against the adapter that will actually send: a settings change after the request was sealed is refused (`DestinationChanged`) and nothing is sent (fixture and fake-CLI tests).
- Destinations: `https`, or plain `http` only to a parsed loopback address (`127.0.0.0/8`, `::1`) or `localhost`; a name such as `127.evil.example.com` is remote (security review finding 1). Ollama is loopback only. A CLI destination is an absolute path to an existing file. No user info, query or fragment; IPv6 must be bracketed. A model name may not start with `-` (it would read as a CLI flag).
- `ProviderKind::data_path` states where the data goes and, for a CLI, what the program can touch.
- Hidden context (answers, verified steps, core findings) is never serialized into the payload (test `hidden_context_never_in_the_payload`).
- For a CLI destination every `@` in the payload becomes U+FF20 (`consent::CLI_AT`) before the digest, so the digest covers exactly what is sent and a planted `@path` cannot make Claude Code or Gemini CLI attach a local file; the reply is mapped back before validation so quotes of the learner's text still match.
- A `PreparedRequest` keeps the texts as composed (with `@`) and derives the payload for its current destination from them: `with_destination` and `with_user_text` never carry U+FF20 over to an API destination (stage 05 follow-up 1). Text edited in a CLI payload is read back with U+FF20 as `@`. Tests `cli_to_api_gives_back_the_at_sign_and_a_fresh_digest`, `api_cli_api_round_trip_matches_a_fresh_prepare_each_time`, `an_edit_made_for_a_cli_survives_the_move_to_an_api`: after any CLI, API, CLI, API path the payload and digest equal a fresh `prepare` for that destination.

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
| `CliAdapter(Codex)` | `codex exec --json --sandbox read-only --skip-git-repo-check --ephemeral --ignore-user-config --ignore-rules -c features.shell_tool=false -c features.unified_exec=false -c features.view_image=false -c features.{apps,plugins,browser_use,computer_use,in_app_browser,image_generation,multi_agent}=false -c web_search="disabled" -c project_doc_max_bytes=0 -c project_root_markers=[] --color never [-m M] -`, prompt on stdin. | Context7 `/openai/codex` (exec/src/cli.rs, features/src/lib.rs, exec_events.rs); 2026-12-21: run as 0.146.0 from nixpkgs, not signed in. |
| `CliAdapter(Custom)` | `<program> <fixed arguments>` exactly as the learner entered them; system and user text on stdin, plain UTF-8 text on stdout (terminal escapes removed). The model field is only a label. Atlas cannot turn this program's tools off. | Fake programs only (`custom_cli_*`). |

CLI process rules (D-31): the program is started directly with an argument list (no shell; test `arguments_pass_without_a_shell`), in a private empty working directory (mode 0700, under `XDG_RUNTIME_DIR` when set, else the system temp directory) removed afterwards, with `env_clear` plus an allowlist (`HOME`, `PATH`, `USER`, `LOGNAME`, `LANG`, `LC_*`, `XDG_*`, TLS certificate variables, and `CLAUDE_CONFIG_DIR` for Claude Code); parent API keys and tokens are never inherited, a key the learner enters for a CLI is passed to that child only (`with_secret_env`). stdout is read as JSON lines under a 2 MiB cap, stderr (16 KiB) is used only to classify the failure (`cli_not_authenticated`, `cli_rate_limited`, `cli_bad_args`, `network_unreachable`, else `cli_failed`) and is never shown or logged. The child runs in its own process group; cancel, timeout, a protocol error or drop kills the group (test `timeout_kills_the_process_group`).

Prompt cache of Claude Code: every request except a chat turn, and a chat turn whose user text is over 6 000 characters, runs with `CLAUDE_CODE_PROMPT_CACHE_TTL=5m`. The program would write for an hour at twice the input price, and a later run reads back only the system text. A short chat turn keeps the program's own choice. The rule is `crates/tutor/src/adapters/cli/cache.rs`; no text that is sent changes.

Prompt cache of the Anthropic API: a chat turn to `https://api.anthropic.com` sends its instructions as one block with `cache_control: {"type":"ephemeral"}`, so Anthropic keeps them for up to five minutes. Other requests and other addresses get the plain string. The conversation itself is in the user message and is not marked.

Isolated homes: Gemini CLI gets `HOME` and `GEMINI_CLI_HOME` pointing at a second private directory whose `.gemini/` holds only links to `oauth_creds.json` and `google_accounts.json`; the one value carried over from the learner's settings is `security.auth.selectedType`, written into the system settings file together with `context.fileName` set to a name that never exists. Codex gets `HOME` pointing at a private directory and `CODEX_HOME` at its `.codex/`, holding only a link to `auth.json` (so `~/.agents/skills` and other home-level files are not visible either). Each call gets one private root (0700): `work/` (the empty working directory), `cfg/` (the isolated home), and empty `.env` and `.gemini/.env` files in the root, so an upward search for `.env` from the working directory stops inside the private tree even when the root sits in the shared system temp directory (no `XDG_RUNTIME_DIR`); test `upward_env_search_stops_inside_the_private_tree` plants a `.env` in the parent. The root also holds an empty `.git` file, and Codex runs with `project_doc_max_bytes=0` and `project_root_markers=[]`, so no `AGENTS.md` or project config above the working directory is loaded (test `codex_project_root_and_docs_stay_inside_the_private_tree` plants a checkout and `AGENTS.md` in the parent; keys from `codex-rs/core/src/agents_md.rs` and `config/src/loader`, not checked on an installed Codex). So no user settings, global `GEMINI.md`/`AGENTS.md`, `.env`, hooks, extensions or MCP servers are loaded, and nothing outside the sealed request is sent (tests `gemini_home_is_isolated_with_sign_in_only`, `codex_home_is_isolated_with_sign_in_only`). The links keep token refreshes in the original files (if a CLI replaces the file by rename, the refresh lands in the temporary copy and the learner may have to sign in again: to be checked with an installed version). Claude Code keeps its own config directory; `--safe-mode --restricted` turn off CLAUDE.md, memory, skills, plugins, hooks, MCP and settings files (checked on the installed 2.1.337).

Tool events fail closed: a Claude `tool_use` (or any non-text block), a Gemini `tool_use`/`tool_result` event, or a Codex item other than `reasoning`, `agent_message`, `todo_list` and `error` (command, file change, MCP call, web search, or a type added later) ends the request with `AdapterError::ToolUse` and kills the process group at once (tests `*_tool_use_fails_closed`, `codex_tool_call_fails_closed`). This also covers a flag or settings key that an installed version ignores: the tool call itself is refused.

Free chat (`RequestKind::FreeChat`, `crate::chat`, `adapters::chat_run`): the reply is Markdown and is streamed as it arrives, so no adapter adds an instruction to reply with JSON (`adapters::chat_stream` is the same with visuals and events, see Free chat; Gemini CLI gets an empty `--prompt`, Ollama no `format: json`). Gemini CLI, Codex and a custom CLI have no separate system channel: stdin then holds `# Instructions` and `# Conversation` sections. Codex messages are separated by a blank line. What arrived before a failure or a cancel is kept in `ChatOutcome::Stopped.partial_text`.

Codex reports lost connections as `error` events and goes on ("Reconnecting... 2/5"); they do not end the request, except a second sign-in error, which no retry can fix.

Custom CLI: the program must be an absolute path to a file and never a command shell or a launcher (`sh`, `bash`, `env`, ...), also not through a link; at most 32 fixed arguments. Path and arguments are part of the destination, so both are in the digest.

A CLI is offered when its program is found in `PATH` (`cli_not_installed` otherwise); `tutor_test` tells whether it runs and is signed in. The runs of 2026-12-21 checked flags, event streams and error texts of Gemini CLI and Codex without a sign-in; a full reply from them is still open.

HTTP rules: one `reqwest` client per adapter with redirects off (a redirect is an error and is not followed), no proxy (a proxy would be an unapproved destination), rustls with the ring provider, a 10 s connect timeout; response bodies capped at 2 MiB (16 MiB from `high` effort on), one line or SSE event at 256 KiB; the body of a failed request is never read (it may echo the request). Mismatched IDs (Anthropic message id, OpenAI chunk id, Ollama model, Claude/Gemini session id, Codex thread id) end the request.

Streams are split by `LineSplitter`: one line is at most 256 KiB whether it arrives over many chunks or whole inside one chunk, and a chunk is split in one pass (cursor based, linear: 200 000 short lines in one chunk take milliseconds; tests `an_over_long_complete_line_inside_one_chunk_is_refused`, `two_hundred_thousand_short_lines_in_one_chunk_split_in_linear_time`). Every token or byte sum is saturating (`Usage::total_input`, `Meter::totals`, `estimate`, the collector's byte cap): a hostile or corrupt count cannot wrap (test `token_sums_saturate_instead_of_wrapping`).

Errors are fixed strings (`AdapterError`): no provider text, header or stderr ever reaches an error, the event stream or the meter (canary tests and the gate's leak scan). Each error has a stable reason code (see Reason codes); `redact` masks a bearer token or a bare JWT through all its dots to the next whitespace (test `a_jwt_is_consumed_through_its_dots`).

On every platform (D-108):

- **Finding programs.** An app started from an icon has a short `PATH`, so the login shell is asked once in the background (`$SHELL -l -c env`, 3 s limit, only the value of the last `PATH=` line is kept, nothing is logged). The search uses the process `PATH`, then that one, then the usual folders that exist (Homebrew, `/usr/local/bin`, `~/.local/bin`, Volta, nvm; on Windows `%APPDATA%\npm` and `%USERPROFILE%\.local\bin`). The folder of the found program goes first in the child's `PATH`, so a Node script finds its Node.
- **An old program first.** When the version of the first program found is too old (`cli_version.rs`) and a suitable one lies further along `PATH`, that one is used (`settle_program`: the look for programs and the detection in Settings; up to 6 places, 15 s in all, 5 s for each place after the first). The choice is kept in memory only, so after a start the old one is refused until the first look has ended.
- **Windows.** `.exe`, `.com` and npm's `.cmd` are looked for by `PATHEXT`. A `.cmd` is never run, since `cmd.exe` would read arguments as commands: the shim is parsed and its target (`node.exe` with the script, or the `.exe`) is started; any other batch file is refused (`cli_not_installed`, for a custom CLI `destination_shell`). The allowlist adds the profile, temp and system variables Node needs.
- **Ending the tree.** Unix: the process group, with `kill` from `PATH`. Windows: a Job Object (`process-wrap`), so helpers of the CLI end too.
- **Sign-in files** of the isolated Codex and Gemini homes are symlinks on Unix. On Windows they are hard links or copies; a refreshed token is written back after the run, only when it is whole and nobody signed in meanwhile.

Residual risks (`ProviderKind::data_path` states the first three in plain words):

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

The desktop host wraps the tutor in the commands below and the conversation command (`desktop/src/tutor/`; the full table with requests and replies is in docs/storage.md, Commands). MVP v2 adds the two provider commands and the three chat commands below. Each is in `desktop/build.rs`, in the `main` capability as `allow-<command>` and in `generate_handler!`; gate 03 checks the three stay in sync.

- Settings: `tutor_config_get`, `tutor_provider_save`, `tutor_provider_remove`, `tutor_slots_set`, `tutor_test` (lists models or runs `--version`; no learner text is sent), `tutor_skills_get`, `tutor_instruction_set`. Profiles, slots, skill switches and instruction overrides persist in `tutor_setting` (migration 5); keys never do.
- Keys: `tutor_key_set`, `tutor_key_clear`, `tutor_keyring_set` (see Keys and keyring).
- A request: `tutor_ask {request_id, skill, thread_id?, session_id?, learner_text}` with an `onEvent` channel builds the task context on the host from the session and the pack (`atlas_tutor::task_context`, answers never included) and replies with one of three routes: `local {skill, output}` (no slot bound, or the skill is local only: the deterministic local tutor answers at once, nothing leaves), `unavailable {code}`, or `finished {outcome, record, session}`: the request was sent at once, `delta` and one `done` event streamed over the channel, and the meter row written. `tutor_cancel` stops a running request; a second request with a running ID is a `conflict`.
- Drafts: `draft_ask` (with `onEvent`: events per attempt; replies `unavailable {code}` or `finished {outcome, code, attempts, max_attempts, pack?, problems?}`), `generated_save`, `generated_discard`, `generated_list`, `generated_clear` (docs/generation.md, Teach me X in the app).
- `pdf_import`: native open dialog, `lopdf` text extraction (docs/dependencies.md), at most 32 MiB; the text comes back for the learner to read and is attached only by them.

MVP v2 adds two commands:

- `tutor_detect_local` (no request) looks for `claude`, `codex`, `gemini` and `opencode` in `PATH`, runs `--version` of those found, and asks Ollama on this computer for its models (1.5 s). Reply `{clis: [{kind, program, path, version_ok}], ollama: {endpoint, models} | null}`. Nothing is saved and no prompt is sent.
- `tutor_connect_found` (no request, D-130; `desktop/src/tutor/auto.rs`, `ui/src/lib/data/auto-connect.svelte.ts`) makes a profile for Claude Code, Codex and OpenCode when none of that kind exists, the learner did not remove it, and the program itself says that it is signed in: `claude auth status --json` with `loggedIn: true`, `codex login status` with "Logged in". An unclear answer connects nothing (`tutor_test` lets it pass). Of the reply only the plan is kept, as one checked word. The strong and cheap slots are filled only when no provider existed at all. Only the app switches this on (`TutorState::with_auto_connect`); smoke runs and tests that do not ask connect nothing.
- `tutor_subscriptions` (no model request, D-130; `crates/tutor/src/adapters/subscription.rs`, `ui/src/lib/data/subscriptions.svelte.ts`) asks each connected Claude Code, Codex and OpenCode (plan and models only) without a key of the learner's for its plan, models and limits: control requests `initialize` and `get_usage` on the input of `claude -p --input-format stream-json`, and `initialize`, `model/list` and `account/rateLimits/read` of `codex app-server`. Both run as isolated as for a question, no message or conversation is started, and both programs may contact their own server. Values are picked by name; the e-mail address and account IDs in the replies are dropped. Asked after the start, when AI & Tutor or the model menu opens (at most once a minute) and after a new connection; kept in the window only. The live check is `cargo test -p atlas-tutor --lib live_subscriptions -- --ignored --nocapture`.
- OpenCode (D-131; `crates/tutor/src/adapters/opencode.rs`) runs as `opencode run --standalone --agent crastum --format json --title Crastum --model <provider/model>` with the question on its input and `OPENCODE_CONFIG_CONTENT` that denies every action, MCP server and plugin. Any tool event or unknown part ends the request (`tool_use`). It never runs without a model: `tutor_detect_local` gives its models in `clis[].models`, `tutor_connect_found` takes the first one of OpenCode Go. Its text comes whole, not word by word. Only 2.5 and later versions of 2 are accepted; before another major version is, run `crates/tutor/tests/opencode_lock.rs` as its first lines say.
- `tutor_active_set {provider_id}` makes a provider the active one: it is bound to the strong and cheap slots; when the learner has bound two different providers there, only the chat slot (cheap) changes. Replies the slots; `tutor_config_get` names the provider in `active`.
- A new profile fills the strong and cheap slots that are empty, so the first one works at once. An edited profile does so only when both are empty.
- `consent_policy` of a profile (`auto`, `topic` or `every`) is ignored since D-115. It stays readable and writable so that stored profiles, backups and older copies keep working. `args` are the fixed arguments of a custom CLI. Both are optional in `tutor_provider_save`: absent keeps the stored value.

## Model and effort

`tutor_model_set {provider_id, model?, effort?}` changes the model and the effort of a profile and nothing else: the endpoint or program stays, so nothing is confirmed again and the key is kept. An absent field keeps the value, `null` resets it to the provider's default. A level outside the profile's `efforts` is refused (code `invalid`) and nothing changes; a new model that does not take the stored level resets it. It replies as `tutor_config_get`, whose providers carry:

- `efforts`: the levels the provider and model accept, in the order `low`, `medium`, `high`, `xhigh`, `max`; empty when it cannot be set;
- `effort`: the learner's choice, one of them, or `null` without one;
- `default_effort`: the level a chat turn asks for without a choice, or `null` when that is left to the provider. It is `low` for Haiku in Claude Code (a blind comparison of 39 pairs of answers, December 2026) and over the Anthropic API; the picker names it;
- `reported_model`: the model ID the provider named in its last successful reply for this profile, or `null`. It is untrusted text (at most 128 bytes of the characters model IDs use), shown and never used as an argument. It is dropped when the profile's model, kind or endpoint changes.

The table of levels is `crates/tutor/src/consent/effort.rs` (sources and date there).

| Provider | Levels | Sent as |
|---|---|---|
| Claude Code CLI | by model; all five for the default and the aliases | `--effort` |
| Anthropic API | by model; none below Opus 4.5 and Sonnet 4.6 | `output_config.effort` (`low` without a choice, omitted for a model that refuses it) |
| Codex CLI | `low` to `high`, `xhigh` from GPT-5.5 and for the default, `max` from GPT-5.6 | `-c model_reasoning_effort="..."` |
| api.openai.com | reasoning models, up to `xhigh` | `reasoning_effort` |
| openrouter.ai | `openai/` and `anthropic/` models | `reasoning.effort` |
| Ollama | `gpt-oss` only, `low` to `high` | `think` |
| Gemini CLI, custom CLI, other servers | none | nothing |

Only the free chat uses the chosen effort. Skill requests, the conversation, pack and goal drafts, topic names, practice tasks and rubric grading are sent as before: their output budgets are small and a long thought counts against them. The effort is part of `Destination`, and so of the approval digest; it is absent without a choice and a `default_effort`, so older digests are unchanged. From `high` on, a chat turn gets longer time limits (600 s, `xhigh` and `max` 900 s) and, over an API, a larger output budget (16 000 and 32 000 tokens).

Efforts and named models are stored under their own `tutor_setting` keys (`provider_efforts`, `reported_models`), written with `providers` in one transaction. An older build reads the profiles as before and ignores both; the schema, backup and sync versions are unchanged.

## Free chat (MVP v2)

The learner asks anything in a thread (D-100); the active provider (the cheap slot) answers in streamed Markdown under the `question` skill. Pure part: `crates/tutor/src/chat.rs`; runner: `adapters::chat_stream`; commands: `desktop/src/tutor/chat.rs`.

- Request: `chat_send {request_id, thread_id, topic_id?, topic_title, mode, ui_locale, message, by_button?, history?, attachment?, scene_state?}` and an `onEvent` channel. The message has at most 4000 characters, `request_id` at most 62. `ui_locale` is `en`, `ru`, `de`, `es` or `pt-BR` (`UI_LANGUAGES`), never `auto`. Of the history at most 16 turns within 24 000 characters are sent. When not all fit, they are the learner's first message (where conditions are usually set, at most 4000 characters) and the latest turns; the user JSON then carries `earlier_turns_left_out: true` and the system text one sentence about it (unless a summary covers them, see below). The page sends its latest 16 turns and the learner's first message. `scene_state` (`{kind, values, lens?}`) must be within the bounds of atlas-core; the prompt gets its parameters and the values the core computes for them. Limits: first output 90 s, 300 s in total, 4096 output tokens, 64 KiB.
- Summary of a long topic (D-132 d, D-136): after a complete reply the host looks at the turns older than the last 8. When 8 of them, or 10 000 characters, are in no summary, it asks the model of the chat for one (`recap/1`, `crates/tutor/src/chat/recap.rs`, `desktop/src/tutor/recap.rs`): the earlier summary and the turns since, at most 40 000 characters a time, at most 1500 characters back. It is kept on this device (`thread_aside`, key `recap`) with the last message it covers and a digest of everything up to there; a digest that does not fit any more makes it useless. A message whose window leaves turns out then carries `recap`, and `earlier_turns_left_out` only if turns are in neither. `chat_ready` and `chat_send` add it in one place (`fill_from_store`). A new question stops a summary; a failed one is tried again 8 turns later. The page is not told; Info shows `recap_turns`. Each request leaves a meter row.
- One drawing anew: `chat_redraw {request_id, thread_id, message_id, index, reason}` with `wrong`, `mistake`, `hard_to_read` or `missing` (`redraw/1`, `crates/tutor/src/chat/redraw.rs`, `desktop/src/tutor/redraw.rs`). Sent are the text of that reply (3000 characters on either side of the place), the drawing as it is seen now and the reason. The answer passes the checks of every visual and is stored as `redraws["<index>"] = {block, reason}` beside `visuals`, which never changes; an older app shows the first drawing. No repair, no `scene_update`. `{status: "ready", message}` or `{status: "failed", code}`; `chat_cancel` stops it.
- Labels of a diagram are measured after it is drawn (`ui/src/screens/lesson/visuals/lint.ts`): what lies outside widens the `viewBox` (at most twice), overlapping labels and text below 9 px show a line with "Draw it again" when a model is connected.
- Prompt `free-chat/8`: one text per mode (`explain`, `guided`, `solo`) and shared rules. Explain fits the length to the question (about 300 words for a new idea, 100 for a follow-up, 150 for another try at what was not understood; a yes-or-no question is answered in its first sentence, the first word says whether a guess is right, and there is no praise and no comfort) and does not ask whether it is clear. Guided waits for an attempt at every new point; after a first wrong attempt it names the idea that is off and waits for the repair; the first "just give me the answer" gets a hint or a smaller question, the second the answer and one small question of the same kind; "ok" is not an attempt. Answer in the language of the latest message (`ui_locale` when it shows none; after a button such as "Simpler", marked `by_button`, the language of the learner's own words), except that a learner writing in the language they study gets the explanations in their own language and the corrected text in the studied one; start with the answer itself, Markdown with `$...$` and `$$...$$`, no long dashes. The learner is addressed in the familiar form ("ты", "du"), here and in the prompts of practice and of a route. It describes the marks the page draws (D-117): links `[[1:words]]` and `\hl{1}{..}` (1 to 3) and German genders `[[m:..]]`, `[[f:..]]`, `[[n:..]]`.
- What the tutor knows about the learner (D-116): the host, never the page, adds `learner` to the user JSON, `{missed: [{name, question, answer, why}], holds: [name]}`, and a short rule to the system text (use it quietly, never recite it; when the message is about a miss, name the slip first; what is remembered well needs no marks). `question` is the prompt of the version that was shown, `why` the repair of the catalogued misconception that the learner's wrong answer matches in that very version; both are absent when they cannot be told. It covers the skills of this thread's packs (lesson and practice) first; what is left of the limit is filled from other topics of the same subject (never for `other` or a topic without a subject), without the packs the learner is asked about on their own right now: by the current solo, review or exam task of any topic until it is over, or by an unfinished check or exam that was not discarded. `missed`: the last result was a miss (not solved, or solved with help), latest first; `answer` is the learner's own last wrong answer (an option by its text), empty after an opened solution or an answer solved with help. `holds`: not missed and the next review at least 5 days after the last answer. No answer key, accepted form or hint is read, and no repair but the one of the learner's own mistake. At most 6 entries of each, at most 120 characters a string and 2160 in all (questions and repairs use what names and answers leave, the latest misses first), one line, marks and control characters removed (`chat/learner.rs`). Nothing known: no field. `context_summary.learner` lists the note exactly as it left.
- Lock: while the thread has an unfinished check or exam, or an open solo, review or exam task, the route is `unavailable` with a `blocked_*` code and nothing is prepared. An unfinished run elsewhere locks the chat while it was touched within the last 2 hours. The host reads this from the store before anything is prepared.
- Sending (D-115): at once, whatever the stored `consent_policy`. The reply is `{route: "unavailable", code}` or `{route: "finished", code, messages, stored}`.
- Events: `delta {seq, text}`, `visual {seq, at, block}`, `restart {seq}` (the program gave up its attempt and starts over: the text and visuals so far are void, a part that stays is sent again) and one last `done {seq, text, visuals, truncated, provider_label, model, meter, context_summary}` or `error {seq, code, detail_key, partial_text, proxy_ignored}` (`proxy_ignored`: a network failure while a proxy variable is set, which Crastum does not use; never its value). `at` is the place in the text in UTF-16 units; `text` equals the deltas in order. The text is untrusted Markdown: the view sanitizes it.
- Visuals: the model may add at most 4 fenced `atlas-visual` JSON blocks. They are taken out of the text while it streams and checked: `scene_update` only for the model on the screen and within its bounds; `function_plot` is computed by `atlas_core::expr` (201 points, a table of 9; no value and poles are gaps) and keeps an optional `link` 1, 2 or 3, the colour of the curve (any other value is dropped, the plot stays); `svg` is parsed strictly and rebuilt from an allowlist of shapes, text and attributes (`chat/svg.rs`; no script, style, link, image, `use`, event handler or external address; no `marker-mid`, and a marker uses no markers, since each level multiplies the drawing). A block that fails becomes `{kind: "failed"}` at its place (at most 4 beside the good ones; a model cannot send this kind) and the text goes on; a reply of broken blocks only is `malformed`.
- Stored: the learner's message as `<request_id>.q` when it is sent, the reply as `<request_id>.a` when it ends, `interrupted` with the partial text and the `code` when it stopped early, with `{mode, model_label, visuals, context_summary}` in the attachment. A message nothing can send (`unavailable`, or refused while it is sealed) is stored the same way, so what the learner wrote is there with Retry after a restart. The same message sent again after that, or after an interrupted reply, is not stored twice. A reply goes on while the learner is on another screen or topic; only Stop, deleting the topic or restoring a backup ends it. Every sent request leaves one meter row.
- `chat_cancel {request_id}` closes the connection or kills the CLI's process group at once.
- Early start of Claude Code (D-128): off by default, a switch in Settings, AI & Tutor. While the learner types, the page calls `chat_ready` with the request it would send (once, again after a minute, and when the mode, the model on the screen or the kind of request changes). The host prepares it like a message, stores nothing, and starts `claude` with the same isolation plus `--input-format stream-json`. The program gets the system text and no word of the message; it contacts Anthropic when it starts. One program waits at a time, for three minutes after the last call, and answers one message. A request that differs in anything fixed at the start (program, model, effort, system text, environment, key) starts its own program. The switch, a change of a provider, its key, its model or of who answers, closing the app and the timeout end the waiting one; a program still starting at that moment ends too (`adapters/cli/spare.rs`, `desktop/src/tutor/ready.rs`).

## Check understanding (MVP v2, session 5)

The last turns of a topic become 1 to 3 short tasks (D-103). Pure part: `crates/tutor/src/practice/`; runners: `adapters::practice_run`, `adapters::rubric_run`; commands: `desktop/src/tutor/practice.rs`. Switch and provider are those of free chat.

- Two kinds of task, never mixed up. **Core tasks** (`kind: core`) become a pack checked by `Pack::check_practice` (at most 3 tasks, answers that can be guessed are never the only goal); atlas-core grades them and a solved one enters the review schedule. **Explain tasks** are answered in the learner's own words and judged by a model: the feedback is labelled as an AI check, stored nowhere and never evidence.
- `practice_from_thread {request_id, thread_id, count}`: the host reads the turns from the store, the page only names the thread. `practice_grade_rubric {request_id, thread_id, prompt, key_points, learner_answer}` asks for feedback. Both send at once (D-115) and reply with a route: `unavailable {code}` or `finished {code, value}`. `chat_cancel` stops either of them.
- The reply to the page never holds the answer key of a core task. Explain steps do carry their key points and sample answer, which the card shows only after an answer.
- A core task is shown only when a number agrees with its `calc`, the hint and `say` do not hold the answer and no two options read the same. The optional `ask` carries the learner's own words when they asked for a task in the chat; `chat_send` then carries `task_follows`, and the tutor leaves the task to the app. Prompts `micro-practice/8` and `rubric/2`. A request also carries `earlier_questions` (the prompts of the last 12 core tasks of the topic, 200 characters each) and `missed` (up to 5 recent misses with the wrong answers), D-133. The app mixes the options of a choice by the ids of the pack and the task, unless their order means something. `takeaways` are 2 to 4 points to remember with the places of the tasks that check them; a bad point is dropped. Two problems cost only the task when the repair did not remove them (`prompt_reveals_answer`, `repeats_earlier_question`), and four are forgiven then (`right_option_stands_out`, `option_without_reason`, `choice_asked_before`, `variant_accepts_mistake`: that variant is dropped). A reply that fails the checks gets one silent repair within the budget of the first request (`practice_invalid` after that, unless one of the two replies can be used as said); nothing invalid is saved or shown, and nothing is saved after a cancel or for a topic deleted meanwhile. For a rubric the model only names the numbers of the matched key points; their texts and the verdict (`solid`, `partial`, `missed`) are the host's. Texts with HTML or SVG tags are refused. The angle brackets of code are not tags and stay as written: exactly the names Python prints (`<module>`, `<lambda>`, `<locals>`, `<stdin>` and the like) and, directly after a name, a generic type (`Vec<T>`, `List<int>`), unless an unfinished tag with an attribute stands before them (`practice/problems.rs`).
- Variants ask the same side as their task (als/wenn, seit/vor, case): a variant that does not plainly refuse a wrong answer the task lists (typed: right, `alt` or wrong case; option: the same words) is the problem `variant_accepts_mistake`, repaired once like any other. Numbers are not compared. A task that lists no wrong answer is not checked. Packs saved before are not checked again and stay as they are: an old card can still come back in a variant that asks the other side and record a success for the old mistake.
- A typed answer that is a name from code (a capital inside a word, or an underscore) is compared with its letter case, whatever the reply set: `stopiteration` gets "check the capitals", not a success.
- The check names the learner's own wrong statement from the conversation as a misconception with a repair (asked of the model, not checked).
- Marks (D-117) belong only to what is shown after the answer: a misconception's `repair` and an explain task's `sample_answer` keep at most two link numbers and the gender marks. In every other string (title, prompt, hint, `say`, options, accepted answers, variants) the marks are removed and the words kept before any check, so a mark neither hides an answer in a hint nor breaks a comparison (`crates/tutor/src/marks.rs`). Lesson drafts (`pack-draft/4`) are cleaned the same way.
- The request carries as `unchecked_points` up to the limit of takeaways the points of the last check that no task proved (`thread_aside`, key `points`, states `open`
  and `compared`; D-134, `desktop/src/tutor/practice.rs`): plain text, each bounded, data and not instructions (`micro-practice/8`).
- `practice_begin {thread_id, session_id, pack_id, pack_rev, task_id}` opens a core task beside the thread's own one: it neither locks the chat nor lifts a solo lock.
- Every sent request, a repair included, leaves one meter row.
- Deleting the topic deletes its questions too, except those with a review card and those the sync knows (docs/storage.md, Deleting a thread).

Live check by hand: `cargo run -p atlas-tutor --example live_tutor [model] [items]` sends made-up requests with these very prompts to the installed `claude` and prints the parsed replies and what the checks refused. Only when named: `t` (tone in three languages), `r` (a long topic with and without its summary), `w` (three drawings made anew).

## Naming a topic, drafting a route (D-118, D-121)

Pure part: `crates/tutor/src/places/`; runners: `adapters::label_run`, `adapters::goal_run`; commands: `desktop/src/tutor/places.rs`. Both are sent at once (D-115) through the activity check, the skill switch, the sealing, the meter and the request log of every other request. The learner's texts and the conversation are JSON data in the user text, never instructions. Prompts `topic-label/3` and `goal-draft/3` (snapshots in `crates/tutor/tests/snapshots/`). The search words come in Russian, English and German, at least two each, whatever the language of the question; the prompt asks for that, no check enforces it.

- `topic_label {request_id, thread_id, ui_locale}` names an own topic once, after its first complete reply. The host reads the first question (2000 characters) and the reply to it (4000) from the store. Switch and provider are those of free chat, which is the cheap slot. The reply is one JSON object `{title, subject, words}`: a title of 2 to 5 words, one of the nine subjects, 6 to 12 search words of up to 40 characters in Russian, English and German (the same word in two languages counts once). No repair: a reply that breaks a rule is `failed` with `invalid_output` and nothing is stored.
- The name replaces only the title made from the first question, and the subject counts only until the learner chooses a place; the search words are set in any case. The reply carries the title and the subject the topic has afterwards. This holds between devices too (docs/sync.md).
- `skipped` means nothing was sent: `built_in`, `labelled` (named before), `no_reply`, `running` (the topic is being named now), or why no model may answer (`needs_model`, `skill_off`, `missing_key`, `blocked_mode_tutor`, `blocked_assessment` and the like). `chat_cancel` stops it.
- `goal_draft {request_id, goal, subject, folder_id, ui_locale}` drafts a route of 6 to 9 steps (2 to 12 are accepted) from the learner's goal (1000 characters). Skill `curriculum`: the strong slot, or without one the provider of the chat. The folder's subject, else the chosen one, wins over the model's. Every bound, unique ids and "requires only earlier steps" are checked by the core; one silent repair, then `failed` with `invalid_output`. Nothing is stored: the learner sees the draft and `goal_save` keeps it. `goal_draft_cancel` stops it.
- Every sent request, a repair included, leaves one meter row.

## Program of a custom CLI, provider address, links

- `tutor_program_pick` shows the native open dialog and replies `{path}` or `null`. `tutor_provider_save` takes a custom CLI only with a path picked in the dialog since the last save, or with the program and the arguments the profile already has (`program_not_picked`): new arguments need a new choice too.
- `tutor_address_confirm {endpoint}` asks in a native dialog whether the conversation may go to this address and replies `true` or `false`. `tutor_provider_save` refuses an unknown address without that (`address_not_confirmed`). An address is scheme, host and port. No question for loopback, for the services Add provider names itself (`KNOWN_HOSTS` in `desktop/src/tutor/address.rs`, `https` on port 443) and for the address the profile already has. One confirmation covers one save.
- `open_link {url}` opens an address in the learner's browser or mail program: only `https` without a user name, and `mailto` with an address, a subject and a text, at most 2048 bytes. The page has no opener permission.

## Conversation commands (no screen uses them)

`converse_ask` served the first Studio screen, which is gone. The host still has it, with its tests; the chat of the lesson and of a learner's own topic goes through `chat_send`. A question about sine goes to the model in the cheap slot under the `question` skill.

- Request: `converse_ask {request_id, request: {topic: "sine", angle, lens, history, message}}`. The message and each of at most 8 history turns are learner text (at most 600 characters, no control characters). The host checks the skill switch, the slot, the provider (an installed program, a key where one is needed) and builds the prompt `studio-converse/1` (`crates/tutor/src/converse.rs`): the system text says what the tutor may do, the user text is JSON with the lesson, the picture open (lens, angle and the core's sine and cosine there), the thread and the message. Limits: first output 90 s, 150 s in total, 700 output tokens, 16 KiB. The request is sent at once (D-115): `{route: "unavailable", code}` (`needs_model`, `skill_off`, `cli_not_installed`, `missing_key`, ...) or `{route: "finished", outcome, record}`.
- The whole reply is checked before it comes back: a JSON object `{text, picture}` with plain text up to 900 characters (no markup, no links), and an optional picture `{lens, start, target, marks}` with angles 0..360. Every value of sine or cosine the text states (decimals, fractions, roots) is recomputed by atlas-core; a wrong one refuses the reply (`wrong_value`). The outcome is `valid` with the reply, `invalid` with the problem codes (the text is never returned), or `stopped` with the reason. The meter row is written as for any request.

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
| `consent_digest_mismatch` | The approval names another digest: the request changed after it was sealed. |
| `consent_destination_changed` | The configured destination changed after the request was sealed; nothing was sent. |
| `consent_wrong_kind` | The request is of another kind than the runner expects (a skill request given to the drafter or the other way round). |
| `consent_repair_not_granted` | A repair attempt outside the budget of the first request. |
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
| `cli_rate_limited` | The program reported a quota, usage or rate limit. The card adds when it ends, read anew from the program (`tutor_subscriptions`), when every used-up window names its end. |
| `cli_model_unavailable` | The program says that the chosen model does not exist or is not open to this account. Known by the words of Claude Code, Codex and OpenCode only (`NO_MODEL` in `cli.rs`). Crastum never changes the model itself. |
| `cli_bad_args` | The program refused its arguments: another version than Atlas knows. |
| `cli_sign_in_unseen` | OpenCode finds no sign-in in its isolated home: it is signed out, or signed in only in `opencode.db`, which is not read. |
| `tool_use` | The program tried to use a tool although tools are off; the request ended. |
| `missing_key` | No API key is set where one is needed, and nothing was sent: Anthropic, and every OpenAI-compatible address except this computer and the learner's own network (loopback, RFC 1918, link-local, fc00::/7, `*.local`). One rule for every request with the learner's text (`Destination::needs_key`, `Inner::key_missing`); `tutor_test` sends none and runs without a key. `needs_key` of a profile is the same answer for the page. |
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
| `built_in` | Only `topic_label`: a built-in lesson has its name. |
| `labelled` | Only `topic_label`: the topic was named before. |
| `no_reply` | Only `topic_label`: the topic has no complete reply yet. |
| `running` | Only `topic_label`: a request that names this topic is running. |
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
