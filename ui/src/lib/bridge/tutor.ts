// The tutor port: the one way screens reach the tutor, model settings, the cost meter,
// pack drafts and PDF import (stage 05). Two adapters implement it:
//   - native (tutor-native.ts): the desktop host's tutor commands through Tauri `invoke`,
//     streaming through a `Channel`;
//   - web (tutor-web.ts): the deterministic local tutor in WebAssembly; every model feature
//     is refused with `unavailable`.
// Shapes mirror the host's JSON (snake_case). Screens never grade and never build a request
// context themselves: the host (or the WASM core) builds it from the stored session.
import type { ChatEvent, ChatReply, ChatRequest } from './chat'
import { PortError, toPortError } from './port'
import type { Practice, PracticeAsk, PracticeBegin, PracticeReply, RubricAsk, RubricGrade } from './practice'
import type { PackSummary, SessionOpened } from './wire'

/** Provider kinds (`open_ai_compatible` is the core's serde spelling of `openai_compatible`). */
export type ProviderKind = 'anthropic' | 'openai_compatible' | 'open_ai_compatible' | 'ollama' | 'claude_cli' | 'gemini_cli' | 'codex_cli' | 'custom_cli'
/** How often requests are confirmed: once per provider, per topic, or every time (D-101). */
export type ConsentPolicy = 'auto' | 'topic' | 'every'
export type SlotName = 'strong' | 'cheap' | 'vision'

export interface ProviderView {
  id: string
  kind: ProviderKind
  label: string
  endpoint: string
  model: string
  /** Fixed arguments of a custom CLI (absent when there are none). */
  args?: string[]
  consent_policy: ConsentPolicy
  has_key: boolean
  key_persistent: boolean
}

export interface KindInfo {
  kind: ProviderKind
  offered: boolean
  needs_key: boolean
  default_endpoint: string
  reason?: string
  /** What to run in a terminal to sign in to a CLI. */
  sign_in?: string
}

export interface SlotsView {
  strong: string | null
  cheap: string | null
  vision: string | null
}

export interface KeyringView {
  available: boolean
  enabled: boolean
}

export interface TutorConfig {
  providers: ProviderView[]
  slots: SlotsView
  /** The provider that answers in the chat (the cheap slot). */
  active: string | null
  keyring: KeyringView
  kinds: KindInfo[]
  price_table_date: string
}

/** One program `tutor_detect_local` looks for; `path` is null when it is not in PATH. */
export interface DetectedCli {
  kind: ProviderKind
  program: string
  path: string | null
  /** `--version` ran. Says nothing about a sign-in: `test` does. */
  version_ok: boolean
}

export interface DetectedLocal {
  clis: DetectedCli[]
  /** A running Ollama and its models. */
  ollama: { endpoint: string; models: string[] } | null
}

export interface SkillInfo {
  id: string
  name: string
  group: string
  enabled: boolean
  locked_on: boolean
  instruction: string
  shipped_instruction: string
  overridden: boolean
  check: string
  output: string
  payload_keys: string[]
  local: boolean
  local_code?: string
  slot: SlotName
}

/** A skill output that passed its contract (payload checked, numbers recomputed by the core). */
export interface ValidatedOutput {
  skill: string
  type: string
  payload: Record<string, unknown>
  references: string[]
  verification: 'verified' | 'unverified_prose'
  recomputed?: unknown
}

export type ChatMode = 'explain' | 'guided' | 'solo'

export type RequestKind =
  | { kind: 'skill' }
  | { kind: 'pack_draft'; attempt: number; max_repairs: number }
  | { kind: 'conversation'; topic: string }
  | { kind: 'free_chat'; thread_id: string; mode: ChatMode }
  | { kind: 'practice'; thread_id: string; attempt: number; max_repairs: number }
  | { kind: 'rubric'; thread_id: string }

export interface Limits {
  first_output_ms: number
  total_ms: number
  max_output_tokens: number
  max_output_bytes: number
}

/** Exactly what would be sent, shown in the consent sheet before anything leaves. */
export interface Preview {
  request_id: string
  skill: string
  kind: RequestKind
  provider: ProviderKind
  destination: string
  endpoint: string
  model: string
  args?: string[]
  data_path: string
  limits: Limits
  system: string
  user: string
  digest: string
}

export type NetworkLabel =
  | { kind: 'on_device' }
  | { kind: 'this_computer'; destination: string }
  | { kind: 'leaves_device'; destination: string; data_path: string }
  | { kind: 'unavailable' }

export type AskReply =
  | { route: 'local'; skill: string; output: ValidatedOutput }
  | { route: 'consent'; preview: Preview; network: NetworkLabel }
  | { route: 'unavailable'; code: string }

/** How a model request ended; `code` is the learner-facing reason code. */
export interface Outcome {
  outcome: 'valid' | 'invalid' | 'refused' | 'cancelled' | 'timed_out' | 'consent_refused' | 'failed'
  code: string
  output?: ValidatedOutput
  [extra: string]: unknown
}

export type TutorEventBody = { kind: 'delta'; text: string } | { kind: 'done'; outcome: Outcome }

export interface TutorEvent {
  request_id: string
  seq: number
  body: TutorEventBody
}

export interface Usage {
  input_tokens: number | null
  output_tokens: number | null
  cache_read_tokens?: number | null
  cache_write_tokens?: number | null
}

export type Cost =
  | { kind: 'estimated'; usd: number; table_date: string; source: string }
  | { kind: 'local' }
  | { kind: 'unknown'; reason: string }
  | { kind: 'none' }

export interface MeterRecord {
  request_id: string
  skill: string
  provider: ProviderKind | string
  model: string
  outcome: string
  /** The reason code of the outcome (host meter rows). */
  code?: string
  duration_ms: number
  usage: Usage
  cost: Cost
  created_utc?: number
}

export interface Totals {
  requests: number
  input_tokens: number
  output_tokens: number
  estimated_usd: number
  unknown_cost_requests: number
}

export interface RunSummary {
  outcome: Outcome
  record: MeterRecord
  session: Totals
}

export interface MeterView {
  session: Totals
  all_time: Totals
  recent: MeterRecord[]
  price_table_date: string
}

export interface DraftProblem {
  code: string
  path: string
}

export type DraftEventBody =
  | { kind: 'attempt_start'; attempt: number; preview: Preview }
  | { kind: 'delta'; text: string }
  | { kind: 'attempt_end'; attempt: number; valid: boolean; problems: DraftProblem[] }
  | { kind: 'done'; outcome: unknown }

export interface DraftEvent {
  request_id: string
  seq: number
  body: DraftEventBody
}

export interface GeneratedPreview {
  pack_id: string
  rev: number
  digest: string
  title: string
  goals: string[]
  nodes: { id: string; title: string; requires: string[] }[]
  tasks: { id: string; node: string; prompt: string; answer_kind: string }[]
  /** `location` is the core's `Location` as JSON (`{pages: [1, 3]}` and so on). */
  sources: { title: string; location: unknown }[]
  origin: unknown
}

export interface DraftSummary {
  outcome: 'accepted' | 'invalid' | 'stopped'
  code: string
  attempts: { attempt: number; digest: string; record: MeterRecord; problems: DraftProblem[] }[]
  max_attempts: number
  pack?: GeneratedPreview
  problems?: DraftProblem[]
}

export interface GeneratedItem {
  pack_id: string
  rev: number
  digest: string
  title: string
  generated: boolean
  /** Short tasks of "Check understanding", not a lesson. */
  practice?: boolean
  saved_utc: number
  placement?: { run_id: string; finished_utc: number; score: number; total: number } | null
  summary: PackSummary
}

export interface PdfText {
  file_name: string
  pages: number
  text: string
  truncated: boolean
  bytes: number
}

export type DraftLevel = 'beginner' | 'intermediate' | 'advanced'

export interface TutorAsk {
  request_id: string
  skill: string
  thread_id?: string | null
  session_id?: string | null
  learner_text: string
}

export interface DraftAsk {
  request_id: string
  topic: string
  goal?: string
  level?: DraftLevel
  source?: unknown
}

export interface ProviderSave {
  id: string
  kind: ProviderKind
  label: string
  endpoint: string
  model: string
  /** Custom CLI arguments; absent keeps the stored ones. */
  args?: string[]
  /** Absent keeps the stored policy (`auto` for a new provider). */
  consent_policy?: ConsentPolicy
}

export interface TutorPort {
  readonly host: 'native' | 'web'
  configGet(): Promise<TutorConfig>
  providerSave(r: ProviderSave): Promise<ProviderView>
  providerRemove(r: { id: string }): Promise<void>
  /** The key goes to the host once; it is never returned, logged or kept by the page. */
  keySet(r: { id: string; key: string }): Promise<ProviderView>
  keyClear(r: { id: string }): Promise<ProviderView>
  keyringSet(r: { enabled: boolean; consent: boolean }): Promise<KeyringView>
  slotsSet(r: Partial<SlotsView>): Promise<SlotsView>
  /** Makes a provider answer in the chat, in one call. */
  activeSet(r: { provider_id: string }): Promise<SlotsView>
  /** Installed CLI programs and a running Ollama; saves nothing, sends no prompt. */
  detectLocal(): Promise<DetectedLocal>
  test(r: { id: string }): Promise<{ code: string; models?: string[] }>
  skillsGet(): Promise<SkillInfo[]>
  instructionSet(r: { skill: string; text: string | null }): Promise<SkillInfo>
  ask(r: TutorAsk): Promise<AskReply>
  run(r: { request_id: string; digest: string }, onEvent: (e: TutorEvent) => void): Promise<RunSummary>
  /** Stops a run, or drops a prepared request (consent declined: nothing is sent). */
  cancel(r: { request_id: string }): Promise<void>
  /**
   * Sends a free chat message, or says what is needed first (consent, a model). Events come
   * only when it was sent; the promise resolves after the last one, with what was stored.
   */
  chatSend(r: ChatRequest, onEvent: (e: ChatEvent) => void): Promise<ChatReply>
  /** Sends the message the learner approved on the consent sheet. */
  chatApproveAndSend(r: { request_id: string; digest: string }, onEvent: (e: ChatEvent) => void): Promise<ChatReply>
  /** Stops a running reply at once (its text so far stays), or drops a prepared message. */
  chatCancel(r: { request_id: string }): Promise<void>
  /**
   * 1 to 3 short tasks on the last turns of a topic. `chatCancel` stops the request or drops a
   * prepared one; both promises then resolve with `cancelled`.
   */
  practiceFromThread(r: PracticeAsk): Promise<PracticeReply<Practice>>
  /** A model's opinion on an explain answer, point by point. */
  practiceGrade(r: RubricAsk): Promise<PracticeReply<RubricGrade>>
  /** Sends the request the learner approved: `kind` names what was prepared. */
  practiceApprove(r: { request_id: string; digest: string }): Promise<PracticeReply<Practice | RubricGrade>>
  /**
   * Opens a guided session on a core task of a practice. The topic's own task stays the topic's:
   * an unfinished practice never locks its chat. Hints and answers go through the content port.
   */
  practiceBegin(r: PracticeBegin): Promise<SessionOpened>
  /** The host's own open dialog for the program of a custom CLI. Null when cancelled. */
  programPick(): Promise<{ path: string } | null>
  /** Opens an `https` or `mailto` address outside the app. */
  openLink(r: { url: string }): Promise<void>
  meterGet(): Promise<MeterView>
  draftAsk(r: DraftAsk): Promise<AskReply>
  draftRun(r: { request_id: string; digest: string }, onEvent: (e: DraftEvent) => void): Promise<DraftSummary>
  generatedSave(r: { pack_id: string }): Promise<GeneratedItem>
  generatedDiscard(r: { pack_id: string }): Promise<void>
  generatedList(): Promise<GeneratedItem[]>
  generatedClear(r: { pack_id: string; run_id: string }): Promise<GeneratedItem>
  /** Native: the host's own open dialog. Null when cancelled. */
  pdfImport(): Promise<PdfText | null>
}

/**
 * The tutor reason code of a tutor refusal (`code: 'tutor'`, `detail.reason`), else the
 * top-level code. Other errors may carry a sentence in `detail.reason` (store validation):
 * that is never a reason code.
 */
export function reasonOf(e: unknown): string {
  const err = toPortError(e)
  if (err.code !== 'tutor') return err.code
  const d = err.detail as { reason?: unknown } | null | undefined
  return d && typeof d === 'object' && typeof d.reason === 'string' ? d.reason : err.code
}

/** A web-demo refusal of a model feature: the desktop app has it. */
export function unavailable(what: string): PortError {
  return new PortError({ code: 'unavailable', message: `${what} works in the desktop app`, retryable: false, detail: { reason: 'needs_model' } })
}

/**
 * Event gate of a streaming request (view side): only events of the active request pass, each
 * with a higher `seq` than the last, and nothing after `done`.
 */
export class EventGate {
  #active: string | null = null
  #seq = -Infinity
  #done = false

  /** Starts gating for a new request; every earlier request's events are dropped from now on. */
  open(requestId: string) {
    this.#active = requestId
    this.#seq = -Infinity
    this.#done = false
  }

  /** Drops everything (the request was withdrawn or the view left). */
  close() {
    this.#active = null
  }

  get active(): string | null {
    return this.#active
  }

  accept(e: { request_id: string; seq: number; body: { kind: string } }): boolean {
    if (this.#active === null || e.request_id !== this.#active || this.#done) return false
    if (typeof e.seq !== 'number' || !(e.seq > this.#seq)) return false
    this.#seq = e.seq
    if (e.body.kind === 'done') this.#done = true
    return true
  }
}

let counter = 0

/** A fresh request ID (letters, digits and dashes, unique in this window). */
export function newRequestId(prefix = 'q'): string {
  counter += 1
  const rand = Math.random().toString(36).slice(2, 8)
  return `${prefix}-${Date.now().toString(36)}-${counter.toString(36)}${rand}`
}
