// The content port: the one way screens reach learning content and the learner's data.
// Two adapters implement it (docs/ui-data.md):
//   - native (desktop/src/commands.rs through Tauri `invoke`), persisted in SQLite;
//   - web (atlas-web WASM bindings for every core transition, state in browser storage).
// Method names follow the host commands (docs/storage.md, "Commands"); requests and
// replies have the same snake_case shapes on both. The UI never grades: correctness
// comes from receipts and results computed by atlas-core.
import type { Scope } from './places'
import type * as W from './wire'

export type PortHost = 'native' | 'web'

/** A refused call: the host's stable code, its English message and the typed detail. */
export class PortError extends Error {
  readonly code: string
  readonly retryable: boolean
  readonly detail: unknown
  /** Where an expression answer could not be read (review 01b, U3). */
  readonly answer: W.ErrorPayload['answer']

  constructor(p: W.ErrorPayload) {
    super(`${p.code}: ${p.message}`)
    this.name = 'PortError'
    this.code = p.code
    this.retryable = p.retryable
    this.detail = p.detail
    this.answer = p.answer
  }

  /** The core refusal behind a `session`, `assessment` or `plan` code (`reason` tag), if any. */
  get reason(): string | undefined {
    const d = this.detail as { cause?: { reason?: unknown }; reason?: unknown } | undefined
    const r = d?.cause?.reason
    return typeof r === 'string' ? r : undefined
  }
}

/** Normalizes anything a host threw into a PortError (never loses the code). */
export function toPortError(e: unknown): PortError {
  if (e instanceof PortError) return e
  if (typeof e === 'object' && e !== null && 'code' in e && typeof (e as { code: unknown }).code === 'string') {
    const p = e as Partial<W.ErrorPayload>
    return new PortError({
      code: p.code as string,
      message: typeof p.message === 'string' ? p.message : '',
      retryable: p.retryable === true,
      detail: p.detail,
      answer: p.answer,
    })
  }
  const message = e instanceof Error ? e.message : String(e)
  return new PortError({ code: 'internal', message, retryable: true })
}

export interface ThreadCreate {
  id: string
  subject: string
  title: string
  kind: W.ThreadKind
  topic?: string | null
}

export interface ThreadStateSave {
  thread_id: string
  seq: number
  note: string
  draft: string
  scene: unknown
  view: unknown
}

export interface MessageAppend {
  id: string
  thread_id: string
  kind: W.MessageKind
  body: string
  attachment?: unknown
  status: 'complete' | 'interrupted'
}

export interface NoteSave {
  id: string
  topic?: string | null
  thread_id?: string | null
  body: string
  /** The text the screen started from: one that came from another computer meanwhile stays beside `body`. */
  base?: string
}

export interface SessionBegin {
  thread_id: string
  session_id: string
  pack_id: string
  pack_rev: number
  task_id: string
  mode: W.Mode
  seed?: number
}

export interface RunStart {
  run_id: string
  thread_id?: string | null
  kind: W.AssessmentKind
  pack_id: string
  pack_rev: number
}

/** The file a web restore reads (the native host opens its own dialog instead). */
export interface BackupSource {
  text: string
  bytes: number
}

export interface ContentPort {
  readonly host: PortHost
  /** Key-free summaries of the built-in packs, in topic order. */
  packList(): Promise<W.PackSummary[]>
  storeStatus(): Promise<W.StoreStatus>
  threadList(r?: { include_archived?: boolean }): Promise<W.ThreadSummary[]>
  threadCreate(r: ThreadCreate): Promise<W.ThreadSummary>
  threadOpen(r: { thread_id: string }): Promise<W.ThreadDetail>
  threadRename(r: { thread_id: string; title: string }): Promise<W.ThreadSummary>
  threadArchive(r: { thread_id: string; archived: boolean }): Promise<W.ThreadSummary>
  /** Deletes the thread with its messages, working state, sessions and runs; notes and review cards stay. */
  threadDelete(r: { thread_id: string }): Promise<void>
  threadPin(r: { thread_id: string; pinned: boolean }): Promise<W.ThreadSummary>
  threadSetMode(r: { thread_id: string; mode: W.ChatMode }): Promise<W.ThreadSummary>
  threadStateSave(r: ThreadStateSave): Promise<W.ThreadState>
  messageAppend(r: MessageAppend): Promise<W.Message>
  messageSearch(r: { query: string }): Promise<W.MessageSearchHit[]>
  noteList(): Promise<W.Note[]>
  noteSave(r: NoteSave): Promise<W.Note>
  /** Resolves to what is left: a text from another computer that `base` did not show. */
  noteDelete(r: { note_id: string; base?: string }): Promise<W.Note | null | void>
  preferencesGet(): Promise<W.Preferences>
  preferencesUpdate(r: W.PreferencePatch): Promise<W.Preferences>
  sessionBegin(r: SessionBegin): Promise<W.SessionOpened>
  sessionOpen(r: { session_id: string }): Promise<W.SessionOpened>
  draftSave(r: { session_id: string; seq: number; scene: W.SceneState }): Promise<number>
  /**
   * The next level of help, decided by the core and recorded before it is returned. Idempotent
   * per `client_event`: a retry of the same event returns the same record (`replayed`).
   */
  hintRequest(r: { session_id: string; client_event: string }): Promise<W.Help>
  /**
   * The learner asked for the solution: nothing is shown and nothing counts as help yet, the
   * session waits for `solutionConfirm` (`view.solution_offered`). Asking again changes nothing.
   * The core refuses it while a lower level is left and in Solo.
   */
  solutionOffer(r: { session_id: string }): Promise<W.SessionOpened>
  /** The learner kept trying: the offer is withdrawn and nothing is recorded. */
  solutionDecline(r: { session_id: string }): Promise<W.SessionOpened>
  /**
   * The one confirmation of an offered solution: records it (the task is finished, outcome
   * `solution_viewed`) and returns it. Idempotent per `client_event`.
   */
  solutionConfirm(r: { session_id: string; client_event: string }): Promise<W.Help>
  /**
   * Idempotent per `client_event`: a retry of the same event replays the stored receipt.
   * `evidence` (reasoning, confidence) is stored apart and never graded (D-62); it is part
   * of the event's identity, so a retry must carry the same evidence.
   */
  attemptSubmit(r: { session_id: string; client_event: string; answer: W.Answer; evidence?: W.AnswerEvidence }): Promise<W.SubmitOutcome>
  runStart(r: RunStart): Promise<W.RunStatus>
  runStatus(r: { run_id: string }): Promise<W.RunStatus>
  runsOpen(): Promise<W.RunStatus[]>
  runPendingSave(r: { run_id: string; text: string }): Promise<W.RunStatus>
  runAnswer(r: { run_id: string; answer: W.Answer; evidence?: W.AnswerEvidence }): Promise<W.RunStatus>
  runFinish(r: { run_id: string }): Promise<W.AssessmentResult>
  planGet(): Promise<W.PlanBook>
  planPropose(r: { goal: string; constraints: W.StudyConstraints; nodes: W.PlanNode[] }): Promise<W.Proposal>
  planProposePlacement(r: { passed: string[] }): Promise<W.Proposal>
  planApply(r: { completed?: string[] }): Promise<number>
  planUndo(): Promise<number>
  /** Native: the save dialog; web: a download. Null when cancelled. */
  backupExport(): Promise<W.SavedFile | null>
  threadExportMarkdown(r: { thread_id: string }): Promise<W.SavedFile | null>
  /** Native: the open dialog (source ignored); web: the chosen file. Null when cancelled. */
  backupPreview(source?: BackupSource): Promise<W.RestorePreview | null>
  backupRestore(r: { token: string; mode: W.RestoreMode }): Promise<W.RestoreReceipt>
  backupDiscard(): Promise<void>

  // ---- stage 04: the learning loop (docs/learning.md) ----
  /** Today's FSRS review queue; `day_start_utc` is the learner's local midnight. */
  reviewQueue(r?: { limit?: number; day_start_utc?: number; scope?: Scope; ahead?: boolean }): Promise<W.ReviewQueue>
  /** Grades one review answer at once (idempotent per `client_event`). */
  reviewAnswer(r: W.ReviewAnswer): Promise<W.ReviewAnswerOutcome>
  /** Confidence against correctness per topic, over every answer whose verdict was seen. */
  calibration(): Promise<W.TopicCalibration[]>
  /** One pack's tasks coloured by the learner's evidence (built-in, lab or generated). */
  knowledgeMap(r: { pack_id: string; pack_rev: number }): Promise<W.KnowledgeMap>
  /** The active plan's prerequisite graph; `not_found` without an active plan. */
  planGraph(r: { done?: string[] }): Promise<W.PlanGraph>
  /** A check mixing items of several packs (exam rules); then the ordinary run calls. */
  mixedCheckStart(r: W.MixedCheckStart): Promise<W.RunStatus>
  /** The solids lab pack (`atlas.solids`), key-free; its tasks run as ordinary sessions. */
  labPack(): Promise<W.PackSummary>
  /** Live lab measurements and the non-visual table, computed by the core. */
  labReading(r: W.LabControls): Promise<W.LabReading>
}

/** True when reasoning or confidence is given (empty evidence is no evidence). */
export function hasEvidence(e: W.AnswerEvidence | undefined | null): e is W.AnswerEvidence {
  return !!e && ((typeof e.reasoning === 'string' && e.reasoning.trim() !== '') || typeof e.confidence === 'number')
}
