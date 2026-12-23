// The free chat of a topic (docs/tutor.md, "Free chat"): one message at a time goes to the
// connected model and its reply streams into the conversation.
//
//   idle -> sending -> streaming -> idle          the policy lets it go at once
//   idle -> sending -> consent -> sending -> …    the policy asks first (approve or decline)
//
// The question and the reply are in the thread from the first moment, under the IDs the host
// stores them with, so nothing is replaced on the screen when the reply ends. The host's answer
// (`finished`) is the last word: what it stored wins over what the events said.
//
// Stop can meet three moments: before the host started the request (cancelling does nothing
// there yet), while it streams, and just as it ends. The wish is therefore kept: it is sent
// again with the first event, a consent sheet that comes after it is declined, and a reply that
// was complete already stays complete.
import type { ChatEvent, ChatMode, ChatReply, ChatRequest, PlacedVisual, SceneSnapshot } from '../../lib/bridge/chat'
import { newRequestId, reasonOf, type NetworkLabel, type Preview, type TutorPort } from '../../lib/bridge/tutor'
import { chatTurnOf, type Attachment, type ChatMessage, type LessonThread } from './state.svelte'

/** Limits of one request (crates/tutor/src/chat.rs). */
export const MAX_MESSAGE = 4000
export const MAX_ATTACHMENT = 8000
const MAX_TURNS = 16

export type ChatPhase = 'idle' | 'sending' | 'consent' | 'streaming'

export interface ChatFlowOptions {
  port: () => TutorPort | null
  locale: () => 'en' | 'ru'
  title: (th: LessonThread) => string
  /** The model on the screen, for the request. */
  scene: (th: LessonThread) => SceneSnapshot | null
  /** A visual arrived: `index` is its place among the reply's visuals. */
  onvisual?: (th: LessonThread, reply: ChatMessage, visual: PlacedVisual, index: number) => void
  /** The host took the message: it is stored there (or its reply is on its way). */
  onsent?: (th: LessonThread, question: ChatMessage) => void
  onended?: (th: LessonThread, reply: ChatMessage) => void
  /** A new message was taken back by Stop or by leaving before it was sent (not by `decline`). */
  onwithdrawn?: (th: LessonThread, question: ChatMessage) => void
}

interface Run {
  id: string
  th: LessonThread
  question: ChatMessage
  reply: ChatMessage
  /** The question was in the conversation before (Retry): declining does not take it back. */
  kept: boolean
  stopping: boolean
  /** Sequence number of the last event used. */
  seq: number
  /** The last event (`done` or `error`) came. */
  closed: boolean
  sent: boolean
}

/** At most `max` characters, never half of a surrogate pair. */
export function clip(text: string, max: number): string {
  const chars = [...text]
  return chars.length > max ? chars.slice(0, max).join('') : text
}

/** Without the control characters the host refuses (a form feed or a terminal escape of a pasted text). */
export const printable = (text: string): string => text.replace(/[^\P{Cc}\n\r\t]/gu, '')

const KIND = { graph: 'scene', notes: 'note', excerpt: 'excerpt' } as const

/** The turns before `question` that the model should know, oldest first. */
export function historyBefore(messages: readonly ChatMessage[], question: ChatMessage): NonNullable<ChatRequest['history']> {
  const end = messages.findIndex((m) => m.id === question.id)
  return messages
    .slice(0, end < 0 ? messages.length : end)
    .filter((m) => m.text.trim() && !m.unsent)
    .slice(-MAX_TURNS)
    .map((m) => ({ role: m.role, text: m.text }))
}

export class ChatFlow {
  phase: ChatPhase = $state('idle')
  preview: Preview | null = $state.raw(null)
  network: NetworkLabel | null = $state.raw(null)
  /** Stop was pressed and the reply has not ended yet. */
  stopping = $state(false)
  #run: Run | null = null
  readonly #o: ChatFlowOptions

  constructor(o: ChatFlowOptions) {
    this.#o = o
  }

  /** The thread the exchange in progress belongs to. */
  busyIn(th: LessonThread | undefined): boolean {
    return !!th && this.phase !== 'idle' && this.#run?.th === th
  }

  /** Sends a new message of the learner. False when another one is on its way. */
  async send(th: LessonThread, text: string, attachment: Attachment | null = null): Promise<boolean> {
    const body = clip(printable(text).trim(), MAX_MESSAGE)
    if (!body || this.phase !== 'idle') return false
    const id = newRequestId('c')
    th.messages.push({ id: `${id}.q`, role: 'learner', text: body, ...(attachment ? { attachment } : {}) })
    // Read back: the array hands out its reactive copy.
    await this.#ask(id, th, th.messages[th.messages.length - 1], false)
    return true
  }

  /**
   * Asks again for the reply to a question of the conversation. A reply that broke off keeps its
   * text; one without a word gives way to the new one.
   */
  async retry(th: LessonThread, question: ChatMessage): Promise<boolean> {
    if (this.phase !== 'idle' || question.role !== 'learner') return false
    const at = th.messages.findIndex((m) => m.id === question.id)
    if (at < 0) return false
    const after = th.messages[at + 1]
    if (after?.chat && after.chat.state !== 'done' && !after.text.trim()) th.messages.splice(at + 1, 1)
    await this.#ask(newRequestId('c'), th, th.messages[at], true)
    return true
  }

  async #ask(id: string, th: LessonThread, question: ChatMessage, kept: boolean) {
    const mode: ChatMode = th.mode
    const history = historyBefore(th.messages, question)
    th.messages.push({
      id: `${id}.a`,
      role: 'tutor',
      text: '',
      chat: { state: 'sending', code: null, label: null, visuals: [], summary: null, truncated: false },
    })
    const run: Run = { id, th, question, reply: th.messages[th.messages.length - 1], kept, stopping: false, seq: 0, closed: false, sent: false }
    this.#run = run
    this.stopping = false
    this.phase = 'sending'
    const port = this.#o.port()
    if (!port) return this.#refused(run, 'needs_model')
    const a = question.attachment
    const request: ChatRequest = {
      request_id: id,
      thread_id: th.id,
      topic_id: th.topic,
      topic_title: clip(printable(this.#o.title(th)), 200),
      mode,
      ui_locale: this.#o.locale(),
      message: printable(question.text),
      history: history.map((h) => ({ ...h, text: printable(h.text) })),
      attachment: a && printable(a.text).trim() ? { kind: KIND[a.kind], text: clip(printable(a.text), MAX_ATTACHMENT), ...(a.label ? { label: clip(printable(a.label), 200) } : {}) } : null,
      scene_state: this.#o.scene(th),
    }
    await this.#follow(run, port, () => port.chatSend(request, (e) => this.#event(run, port, e)))
  }

  /** The learner allowed exactly what the sheet showed. */
  async approve(): Promise<void> {
    const run = this.#run
    const p = this.preview
    const port = this.#o.port()
    if (this.phase !== 'consent' || !run || !p) return
    this.preview = null
    this.network = null
    this.phase = 'sending'
    if (!port) return this.#refused(run, 'needs_model')
    await this.#follow(run, port, () => port.chatApproveAndSend({ request_id: p.request_id, digest: p.digest }, (e) => this.#event(run, port, e)))
  }

  /** Nothing is sent; a new message is taken out of the conversation and returned. */
  decline(): ChatMessage | null {
    const run = this.#run
    if (this.phase !== 'consent' || !run) return null
    void this.#o.port()?.chatCancel({ request_id: run.id }).catch(() => undefined)
    return this.#withdraw(run)
  }

  /** Stops the reply; the text that came stays. */
  stop() {
    const run = this.#run
    if (!run) return
    if (this.phase === 'consent') {
      void this.#o.port()?.chatCancel({ request_id: run.id }).catch(() => undefined)
      return this.#takeBack(run)
    }
    if (run.stopping) return
    run.stopping = true
    this.stopping = true
    void this.#o.port()?.chatCancel({ request_id: run.id }).catch(() => undefined)
  }

  async #follow(run: Run, port: TutorPort, call: () => Promise<ChatReply>) {
    let reply: ChatReply
    try {
      reply = await call()
    } catch (e) {
      if (this.#run !== run) return
      // Events came: the message is stored and the reply broke off here. Else nothing was sent.
      if (run.sent) this.#end(run, reasonOf(e))
      else this.#refused(run, reasonOf(e))
      return
    }
    if (this.#run !== run) return
    if (reply.route === 'unavailable') return this.#refused(run, reply.code)
    if (reply.route === 'needs_consent') {
      if (run.stopping) {
        void port.chatCancel({ request_id: run.id }).catch(() => undefined)
        return this.#takeBack(run)
      }
      this.preview = reply.preview
      this.network = reply.network
      this.phase = 'consent'
      return
    }
    this.#sent(run)
    const stored = reply.messages.find((m) => m.id === run.reply.id)
    const turn = stored ? chatTurnOf(stored) : undefined
    if (stored && turn) {
      run.reply.text = stored.body
      const seen = run.reply.chat?.visuals.length ?? 0
      run.reply.chat = turn
      turn.visuals.slice(seen).forEach((v, i) => this.#o.onvisual?.(run.th, run.reply, v, seen + i))
    }
    this.#end(run, reply.code)
  }

  #event(run: Run, port: TutorPort, e: ChatEvent) {
    // Nothing after the last event, of an older request, or out of order.
    if (this.#run !== run || run.closed || e.seq <= run.seq) return
    run.seq = e.seq
    const chat = run.reply.chat
    if (!chat) return
    if (!run.sent) {
      this.#sent(run)
      // Stop came before the host knew the request: it can be cancelled now.
      if (run.stopping) void port.chatCancel({ request_id: run.id }).catch(() => undefined)
    }
    if (e.kind === 'delta') {
      run.reply.text += e.text
      if (chat.state === 'sending') chat.state = 'streaming'
      this.phase = 'streaming'
    } else if (e.kind === 'visual') {
      chat.visuals.push({ at: e.at, block: e.block })
      this.#o.onvisual?.(run.th, run.reply, { at: e.at, block: e.block }, chat.visuals.length - 1)
    } else if (e.kind === 'done') {
      run.closed = true
      run.reply.text = e.text
      chat.label = e.model ? `${e.provider_label} · ${e.model}` : e.provider_label
      chat.summary = e.context_summary
      chat.truncated = e.truncated
      chat.state = 'done'
    } else {
      run.closed = true
      if (e.partial_text) run.reply.text = e.partial_text
      chat.code = e.code
    }
  }

  #sent(run: Run) {
    if (run.sent) return
    run.sent = true
    delete run.question.unsent
    this.#o.onsent?.(run.th, run.question)
  }

  #end(run: Run, code: string) {
    const chat = run.reply.chat
    if (chat) {
      if (code === 'valid') {
        chat.state = 'done'
        chat.code = null
      } else {
        chat.state = code === 'cancelled' ? 'interrupted' : 'failed'
        chat.code = code
      }
    }
    this.#close()
    this.#o.onended?.(run.th, run.reply)
  }

  /** The host did not take the message: it is in this window only, with the reason under it. */
  #refused(run: Run, code: string) {
    // Stopped before it was sent: nothing to explain.
    if (run.stopping && code === 'cancelled') return this.#takeBack(run)
    if (!run.kept || run.question.unsent) run.question.unsent = true
    this.#end(run, code)
  }

  #takeBack(run: Run) {
    const gone = this.#withdraw(run)
    if (gone) this.#o.onwithdrawn?.(run.th, gone)
  }

  #withdraw(run: Run): ChatMessage | null {
    const gone = run.kept ? [run.reply.id] : [run.reply.id, run.question.id]
    run.th.messages = run.th.messages.filter((m) => !gone.includes(m.id))
    this.#close()
    return run.kept ? null : run.question
  }

  #close() {
    this.#run = null
    this.preview = null
    this.network = null
    this.stopping = false
    this.phase = 'idle'
  }
}
