// Per-thread lesson state for this window: the explorer, the task in progress, its answer
// controls and receipts, hint, mode, composer draft, attachment, notes and the tutor
// conversation (stored as thread messages through the content port). Tasks, receipts and hints come from atlas-core through the content port;
// the composer draft, the explorer and the note are saved in the store (docs/ui-data.md).
import type { Topic, TopicId } from '../../lib/demo'
import type { Answer, HintContent, Message, NotAskedDetail, Receipt, SessionOpened } from '../../lib/bridge/wire'
import type { ChatMode, ContextSummary, PlacedVisual } from '../../lib/bridge/chat'
import type { ProviderKind } from '../../lib/bridge/tutor'
import type { TutorReply } from './tutor-reply'
import type { PracticeFlow } from './practice.svelte'
import { asVisuals } from './visuals/stored'
import { OPENING, noPicture, type ScenePicture } from './visuals/scene'
import { freshMemory, type Memory } from './talk/tutor'
import { emptyDraft, type AnswerDraft } from '../../lib/data/answer'
import { spoken, type Say } from '../../lib/i18n'
import { SubmitGate } from '../../lib/data/submit'
import { emptyEvidence, type EvidenceDraft } from '../../lib/data/evidence'

export interface Attachment {
  kind: 'graph' | 'notes' | 'excerpt'
  text: string
  /** Name of the file an excerpt comes from. */
  label?: string
}

/** One learner message waiting to send when the current tutor reply completes. */
export interface QueuedMessage {
  text: string
  attachment: Attachment | null
}

/** A reply of the connected model (free chat, docs/tutor.md). */
export interface ChatTurn {
  /** sending: nothing arrived yet. interrupted: the learner stopped it. failed: `code` says why. */
  state: 'sending' | 'streaming' | 'done' | 'interrupted' | 'failed'
  code: string | null
  /** Who answered: the provider's label and the model; null until it is known. */
  label: string | null
  visuals: PlacedVisual[]
  summary: ContextSummary | null
  /** The provider stopped at its token limit. */
  truncated: boolean
  /** A system proxy was set on this computer and not used for the failed request. */
  proxyIgnored?: boolean
  /** Provider asked for this turn, known until the window closes. */
  provider?: ProviderKind
  /** Whether that provider used the learner's own key. */
  providerHasKey?: boolean
}

/** A reply of the offline script (offline.ts); `visuals` moves the model as a reply does. */
export interface OfflineTurn {
  intent: string
  visuals: PlacedVisual[]
}

export interface ChatMessage {
  /** Message ID in the store. */
  id: string
  role: 'learner' | 'tutor'
  text: string
  /** Learner: what was attached. */
  attachment?: Attachment
  /** Learner: the host did not send it (or the script did not answer): left out of the history. */
  unsent?: boolean
  /** Learner: answered in this mode, whatever the thread's mode is ("Just explain"). */
  mode?: ChatMode
  /** Tutor: a model's reply. */
  chat?: ChatTurn
  /** Tutor: the offline script's reply. */
  offline?: OfflineTurn
  /** Tutor: a reply of the skill requests used before MVP v2 (validated output, or the failure). */
  reply?: TutorReply
}

function isAttachment(v: unknown): v is Attachment {
  const a = v as Attachment | null
  return !!a && typeof a === 'object' && (a.kind === 'graph' || a.kind === 'notes' || a.kind === 'excerpt') && typeof a.text === 'string'
}

const ATTACHED = { scene: 'graph', note: 'notes', excerpt: 'excerpt' } as const

/** The attachment of a learner message as the free chat stores it. */
function chatAttachment(v: unknown): Attachment | undefined {
  const a = v as { kind?: unknown; label?: unknown; text?: unknown } | null | undefined
  if (!a || typeof a !== 'object' || typeof a.text !== 'string') return undefined
  const kind = ATTACHED[a.kind as keyof typeof ATTACHED]
  return kind ? { kind, text: a.text, ...(typeof a.label === 'string' && a.label ? { label: a.label } : {}) } : undefined
}

/** A stored reply of a model, or undefined when the attachment is something else. */
export function chatTurnOf(m: Message): ChatTurn | undefined {
  const a = m.attachment as { model_label?: unknown; visuals?: unknown; redraws?: unknown; context_summary?: unknown; code?: unknown; truncated?: unknown } | null
  if (!a || typeof a !== 'object' || typeof a.model_label !== 'string') return undefined
  const code = typeof a.code === 'string' ? a.code : null
  return {
    state: m.status === 'complete' ? 'done' : code === 'cancelled' ? 'interrupted' : 'failed',
    code: m.status === 'complete' ? null : (code ?? 'internal'),
    label: a.model_label,
    visuals: asVisuals(a.visuals, m.body, a.redraws),
    summary: a.context_summary && typeof a.context_summary === 'object' ? (a.context_summary as ContextSummary) : null,
    truncated: a.truncated === true,
  }
}

function isReply(v: unknown): v is TutorReply {
  const r = v as TutorReply | null
  return (
    !!r &&
    typeof r === 'object' &&
    (r.source === 'local' || r.source === 'model') &&
    ['done', 'interrupted', 'failed'].includes(r.state) &&
    typeof r.skill === 'string'
  )
}

/** The conversation as stored: learner and tutor messages (system receipts stay out). Stored
 *  JSON is from a file or another version, so only the expected shapes are used. */
export function chatOf(messages: readonly Message[]): ChatMessage[] {
  const out: ChatMessage[] = []
  const talk = messages.filter((m) => m.kind === 'learner' || m.kind === 'tutor')
  talk.forEach((m, i) => {
    const a = (m.attachment ?? null) as { composer?: unknown; tutor?: unknown; attachment?: unknown; offline?: unknown } | null
    if (m.kind === 'learner') {
      out.push({ id: m.id, role: 'learner', text: m.body.trim(), attachment: isAttachment(a?.composer) ? a.composer : chatAttachment(a?.attachment) })
      return
    }
    if (isReply(a?.tutor)) {
      out.push({ id: m.id, role: 'tutor', text: m.body, reply: { ...a.tutor, text: '' } })
      return
    }
    const off = a?.offline as { intent?: unknown; visuals?: unknown } | undefined
    if (off && typeof off === 'object') {
      out.push({ id: m.id, role: 'tutor', text: m.body, offline: { intent: typeof off.intent === 'string' ? off.intent : '', visuals: asVisuals(off.visuals, m.body) } })
      return
    }
    const chat = chatTurnOf(m)
    // A reply that failed before its first word says nothing once another one followed it.
    if (!chat || (chat.state !== 'done' && !m.body.trim() && i < talk.length - 1)) return
    out.push({ id: m.id, role: 'tutor', text: m.body, chat })
  })
  return out
}

/** One graded attempt of the current task: the core's receipt and, when sent from this window, the answer. */
export interface Tried {
  receipt: Receipt
  answer: Answer | null
}

export class LessonThread {
  readonly id: string
  /** Built-in topic, or null for the learner's own topic (no lesson yet: conversation only). */
  readonly topic: TopicId | null
  readonly start: number
  /** Explorer: the slider value and, for the parabola and the line, the second parameter (k, b). */
  value = $state(0)
  shift = $state(0)
  /** How the tutor answers here (kept on the thread). Solo also turns off help in the tasks. */
  mode: ChatMode = $state('explain')
  /** What the wheel points out, from the last reply that moved it. */
  picture: ScenePicture = $state.raw(noPicture())
  /** The one card that shows the live model (`OPENING`, or a message's card); the others are folded. */
  sceneAt = $state(OPENING)
  /** What the offline script remembers of this conversation. */
  memory: Memory = freshMemory()
  draft = $state('')
  attachment: Attachment | null = $state(null)
  /** One message queued on Enter while a reply runs; sent after a complete reply. */
  queued: QueuedMessage | null = $state(null)
  notes = $state('')
  /** The stored text `notes` started from: a save replaces only that one (docs/sync.md). */
  noteBase = ''
  /** Note saves run one after another: each starts from what the one before left. */
  noteSaving: Promise<unknown> = Promise.resolve()
  messages: ChatMessage[] = $state([])
  /** The stored conversation has been read into `messages`. */
  chatLoaded = false
  /** "Check understanding" of this conversation; kept while the window is open. */
  practice: PracticeFlow | null = $state.raw(null)
  tableOpen = $state(false)
  /** Feed scroll position when the learner left the thread; null before the first visit. */
  scroll: number | null = null

  /** The learner's data of this thread has been read (explorer, draft, note, task). */
  loaded = $state(false)
  /** The task in progress (core session) and its answer controls. A generated lesson puts its
   *  open task's session here too: tutor requests carry it (the task context and its mode). */
  session: SessionOpened | null = $state.raw(null)
  /** A generated lesson is opening its task session: a tutor request waits for it. */
  opening: Promise<void> | null = null
  answer: AnswerDraft = $state(emptyDraft({ kind: 'integer' }))
  /** Reasoning and confidence for the next answer (D-62); cleared once an answer is recorded. */
  evidence: EvidenceDraft = $state(emptyEvidence())
  tried: Tried[] = $state.raw([])
  /** The next task after a solved one (core `SubmitOutcome.next`). */
  next: string | null = $state(null)
  hint: HintContent | null = $state.raw(null)
  /** The event of a hint request on its way; a failed request is retried with the same event. */
  hintEvent: string | null = null
  /** The event of a solution confirmation on its way; a failed one is retried with the same event. */
  solutionEvent: string | null = null
  /** A request for help (hint, offer, confirmation) is on its way. */
  hintBusy = $state(false)
  /** The last Check sent an answer that was graded already: it was not graded again (D-71). */
  unchanged = $state(false)
  /** The last typed answer was close and not taken as an attempt; gone on the next edit. */
  near: NotAskedDetail['why'] | null = $state(null)
  /** Why the last action failed, in the learner's words (an unreadable expression says where). */
  #error: Say | null = $state.raw(null)
  get error(): string | null {
    return spoken(this.#error)
  }
  set error(say: Say | null) {
    this.#error = say
  }
  busy = $state(false)
  readonly gate = new SubmitGate()

  constructor(id: string, topic: Topic | null) {
    this.id = id
    this.topic = topic?.id ?? null
    this.start = topic?.range.start ?? 0
    this.value = this.start
  }

  get solo(): boolean {
    return this.mode === 'solo'
  }

  get solved(): boolean {
    return this.session?.view.solved === true || this.tried.some((x) => x.receipt.solved)
  }

  /** The most recent receipt of the current task, if any. */
  get last(): Tried | undefined {
    return this.tried.at(-1)
  }
}

// Plain map: threads are created while deriving the current one, which must not write state.
const threads = new Map<string, LessonThread>()
let seq = 0

/** State of thread `id` (created on first visit). */
export function lessonThread(id: string, topic: Topic | null): LessonThread {
  let s = threads.get(id)
  if (!s || s.topic !== (topic?.id ?? null)) {
    s = new LessonThread(id, topic)
    threads.set(id, s)
  }
  return s
}

/** The threads this window has opened. */
export function openThreads(): LessonThread[] {
  return [...threads.values()]
}

/** Forgets every thread of this window (after a restore replaced the learner's data). */
export function resetLessonThreads() {
  threads.clear()
}

/** A request from another screen for the lesson of a thread: open its Notes sheet, attach an excerpt, or jump to a message on arrival. */
export const lessonRequest: {
  notesFor: string | null
  attach: { threadId: string; attachment: Attachment } | null
  message: { threadId: string; messageId: string } | null
} = $state({ notesFor: null, attach: null, message: null })

/** A fresh message ID for the store (`m-` + time + counter + random). */
export function nextMessageId(): string {
  return `m-${Date.now().toString(36)}-${(++seq).toString(36)}${Math.random().toString(36).slice(2, 6)}`
}
