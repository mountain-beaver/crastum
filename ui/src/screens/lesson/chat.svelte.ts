// The free chat of a topic (docs/tutor.md, "Free chat"): one message at a time goes to the
// connected model and its reply streams into the conversation.
//
//   idle -> sending -> streaming -> idle
//
// The question and the reply are in the thread from the first moment, under the IDs the host
// stores them with, so nothing is replaced on the screen when the reply ends. The host's answer
// (`finished`) is the last word: what it stored wins over what the events said.
//
// Stop can meet three moments: before the host started the request (cancelling does nothing
// there yet), while it streams, and just as it ends. The wish is therefore kept: it is sent
// again with the first event, and a reply that was complete already stays complete.
import type { ChatEvent, ChatHistoryTurn, ChatMode, ChatReply, ChatRequest, PlacedVisual, SceneSnapshot } from '../../lib/bridge/chat'
import { wantsTask } from '../../lib/data/wants-task'
import type { Language } from '../../lib/i18n'
import { newRequestId, reasonOf, type TutorPort } from '../../lib/bridge/tutor'
import { chatTurnOf, type Attachment, type ChatMessage, type LessonThread, type QueuedMessage } from './state.svelte'
import { fromButton } from './button-words'
import { restoreQueued } from './queue'

/** Limits of one request (crates/tutor/src/chat.rs). */
export const MAX_MESSAGE = 4000
export const MAX_ATTACHMENT = 8000
const MAX_TURNS = 16
/** How often typing says again that a message is coming: a started program waits three minutes. */
const READY_AGAIN = 60_000

export type ChatPhase = 'idle' | 'sending' | 'streaming'

export interface ChatFlowOptions {
  port: () => TutorPort | null
  locale: () => Language
  title: (th: LessonThread) => string
  /** The model on the screen, for the request. */
  scene: (th: LessonThread) => SceneSnapshot | null
  /** A visual arrived: `index` is its place among the reply's visuals. */
  onvisual?: (th: LessonThread, reply: ChatMessage, visual: PlacedVisual, index: number) => void
  /** The host started the reply over: text and visuals so far were cleared. */
  onrestart?: (th: LessonThread, reply: ChatMessage) => void
  /** A reply started streaming or waiting for the model. */
  onstarted?: (th: LessonThread) => void
  /** The host took the message: it is stored there (or its reply is on its way). */
  onsent?: (th: LessonThread, question: ChatMessage) => void
  onended?: (th: LessonThread, reply: ChatMessage) => void
  /** A checked task may follow a reply here (not in Solo, not where no model can write one). */
  tasks?: (th: LessonThread) => boolean
  /** The reply to a request for a task is complete: at most once for one message. */
  ontask?: (th: LessonThread, reply: ChatMessage, question: ChatMessage) => void
  /** A new message was taken back by Stop or by leaving before it was sent. */
  onwithdrawn?: (th: LessonThread, question: ChatMessage) => void
  /** Sends a queued message through the normal send path; returning false puts it back in the composer. */
  sendQueued?: (th: LessonThread, item: QueuedMessage) => boolean | Promise<boolean>
  /** Notifies that `th.queued` was cleared or returned to the composer so the draft can be persisted. */
  onqueued?: (th: LessonThread, item: QueuedMessage | null) => void
  /** True when the topic was deleted and nothing more may be sent in it. */
  gone?: (th: LessonThread) => boolean
}

interface Run {
  id: string
  th: LessonThread
  question: ChatMessage
  reply: ChatMessage
  /** The question was in the conversation before (Retry): Stop does not take it back. */
  kept: boolean
  stopping: boolean
  /** Sequence number of the last event used. */
  seq: number
  /** The last event (`done` or `error`) came. */
  closed: boolean
  sent: boolean
  /** The learner asked for a task with this message. */
  task: boolean
  /** The error event noted that a system proxy was ignored. */
  proxyIgnored: boolean
  /** The reply started over after Stop: its new pieces are not shown. */
  frozen: boolean
  /** End handling already ran for this run: callbacks and queued send fire at most once. */
  ended: boolean
}

/** At most `max` characters, never half of a surrogate pair. */
export function clip(text: string, max: number): string {
  const chars = [...text]
  return chars.length > max ? chars.slice(0, max).join('') : text
}

/** Without the control characters the host refuses (a form feed or a terminal escape of a pasted text). */
export const printable = (text: string): string => text.replace(/[^\P{Cc}\n\r\t]/gu, '')

const KIND = { graph: 'scene', notes: 'note', excerpt: 'excerpt' } as const

/**
 * The turns before `question` that the model should know, oldest first: the latest ones, and
 * the learner's first message when it is older. The host keeps it and tells the model that
 * turns are missing.
 */
export function historyBefore(messages: readonly ChatMessage[], question: ChatMessage): NonNullable<ChatRequest['history']> {
  const end = messages.findIndex((m) => m.id === question.id)
  const said = messages.slice(0, end < 0 ? messages.length : end).filter((m) => m.text.trim() && !m.unsent)
  const turns = said.slice(-MAX_TURNS)
  const first = said.find((m) => m.role === 'learner')
  if (first && !turns.includes(first)) turns.unshift(first)
  return turns.map((m) => ({ role: m.role, text: m.text }))
}

export class ChatFlow {
  phase: ChatPhase = $state('idle')
  /** Stop was pressed and the reply has not ended yet. */
  stopping = $state(false)
  #run: Run | null = null
  /** Questions whose task was started. */
  readonly #tasked = new Set<string>()
  readonly #o: ChatFlowOptions

  constructor(o: ChatFlowOptions) {
    this.#o = o
  }

  /** The thread the exchange in progress belongs to. */
  busyIn(th: LessonThread | undefined): boolean {
    return !!th && this.phase !== 'idle' && this.#run?.th === th
  }

  /**
   * Sends a new message of the learner. False when another one is on its way. `only` answers
   * this one message in that mode; the thread keeps its own.
   */
  async send(th: LessonThread, text: string, attachment: Attachment | null = null, only?: ChatMode): Promise<boolean> {
    const body = clip(printable(text).trim(), MAX_MESSAGE)
    if (!body || this.phase !== 'idle') return false
    const id = newRequestId('c')
    th.messages.push({ id: `${id}.q`, role: 'learner', text: body, ...(attachment ? { attachment } : {}), ...(only ? { mode: only } : {}) })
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
    const mode: ChatMode = question.mode ?? th.mode
    const history = historyBefore(th.messages, question)
    th.messages.push({
      id: `${id}.a`,
      role: 'tutor',
      text: '',
      chat: { state: 'sending', code: null, label: null, visuals: [], summary: null, truncated: false },
    })
    const task = this.#task(th, question.text)
    const run: Run = { id, th, question, reply: th.messages[th.messages.length - 1], kept, stopping: false, seq: 0, closed: false, sent: false, task, proxyIgnored: false, frozen: false, ended: false }
    this.#run = run
    this.stopping = false
    this.phase = 'sending'
    this.#o.onstarted?.(th)
    const port = this.#o.port()
    if (!port) return this.#refused(run, 'needs_model')
    const request = this.#request(id, th, question, mode, history, task)
    await this.#follow(run, () => port.chatSend(request, (e) => this.#event(run, port, e)))
  }

  #task = (th: LessonThread, text: string): boolean => !!this.#o.tasks?.(th) && wantsTask(text)

  #request(id: string, th: LessonThread, question: ChatMessage, mode: ChatMode, history: ChatHistoryTurn[], task: boolean): ChatRequest {
    const a = question.attachment
    return {
      request_id: id,
      thread_id: th.id,
      topic_id: th.topic,
      topic_title: clip(printable(this.#o.title(th)), 200),
      mode,
      ui_locale: this.#o.locale(),
      message: printable(question.text),
      ...(fromButton(question.text) ? { by_button: true } : {}),
      history: history.map((h) => ({ ...h, text: printable(h.text) })),
      attachment: a && printable(a.text).trim() ? { kind: KIND[a.kind], text: clip(printable(a.text), MAX_ATTACHMENT), ...(a.label ? { label: clip(printable(a.label), 200) } : {}) } : null,
      scene_state: this.#o.scene(th),
      ...(task ? { task_follows: true } : {}),
    }
  }

  /** What was last said to be coming, and when. */
  #coming = { what: '', at: 0 }

  /**
   * The learner types `text`: the host may start the program that will answer. Said once, and
   * again when the program would be told something else or has waited a while.
   */
  typing(th: LessonThread, text: string, attachment: Attachment | null, now = Date.now()) {
    const port = this.#o.port()
    if (!port || this.phase !== 'idle' || !text.trim()) return
    const task = this.#task(th, text)
    const what = JSON.stringify([th.id, th.mode, task, this.#o.scene(th)?.kind, th.messages.length])
    if (this.#coming.what === what && now - this.#coming.at < READY_AGAIN) return
    this.#coming = { what, at: now }
    const question: ChatMessage = { id: 'typing', role: 'learner', text: clip(text.trim(), MAX_MESSAGE), ...(attachment ? { attachment } : {}) }
    const request = this.#request(newRequestId('r'), th, question, th.mode, historyBefore(th.messages, question), task)
    void port.chatReady(request).catch(() => undefined)
  }

  /** Stops the reply; the text that came stays, and any queued message goes back to the composer. */
  stop() {
    const run = this.#run
    if (!run || run.stopping) return
    run.stopping = true
    this.stopping = true
    // Not sent yet: the message itself may come back too, and then goes before the queued one.
    if (run.sent) this.#putBack(run.th)
    void this.#o.port()?.chatCancel({ request_id: run.id }).catch(() => undefined)
  }

  async #follow(run: Run, call: () => Promise<ChatReply>) {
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
    this.#sent(run)
    const stored = reply.messages.find((m) => m.id === run.reply.id)
    const turn = stored ? chatTurnOf(stored) : undefined
    if (stored && turn) {
      run.reply.text = stored.body
      const seen = run.reply.chat?.visuals.length ?? 0
      if (run.proxyIgnored) turn.proxyIgnored = true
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
    if (e.kind === 'restart') {
      // After Stop the partial reply stays as stopped: this and what follows it change nothing.
      if (run.stopping) {
        run.frozen = true
        return
      }
      run.reply.text = ''
      chat.visuals = []
      chat.state = 'sending'
      this.phase = 'sending'
      this.#o.onrestart?.(run.th, run.reply)
    } else if (run.frozen && (e.kind === 'delta' || e.kind === 'visual')) {
      return
    } else if (e.kind === 'delta') {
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
      if (e.proxy_ignored) {
        run.proxyIgnored = true
        chat.proxyIgnored = true
      }
    }
  }

  #sent(run: Run) {
    if (run.sent) return
    run.sent = true
    delete run.question.unsent
    this.#o.onsent?.(run.th, run.question)
  }

  #end(run: Run, code: string) {
    if (run.ended) return
    run.ended = true
    const complete = code === 'valid' && !run.stopping
    const chat = run.reply.chat
    if (chat) {
      if (code === 'valid') {
        chat.state = 'done'
        chat.code = null
        delete chat.proxyIgnored
      } else {
        chat.state = code === 'cancelled' ? 'interrupted' : 'failed'
        chat.code = code
        if (run.proxyIgnored) chat.proxyIgnored = true
      }
    }
    this.#close()
    this.#o.onended?.(run.th, run.reply)
    // A reply that failed or was stopped starts nothing.
    if (run.task && complete && !this.#tasked.has(run.question.id)) {
      this.#tasked.add(run.question.id)
      this.#o.ontask?.(run.th, run.reply, run.question)
    }
    this.#afterEnd(run.th, complete && !run.stopping)
  }

  /** The host did not send the message: the reason goes under it. The host keeps what was written. */
  #refused(run: Run, code: string) {
    // Stopped before it was sent: nothing to explain.
    if (run.stopping && code === 'cancelled') return this.#takeBack(run)
    if (!run.kept || run.question.unsent) run.question.unsent = true
    this.#end(run, code)
  }

  /** The request leaves the conversation: a new message is handed back to the composer. */
  #takeBack(run: Run) {
    if (run.ended) return
    run.ended = true
    const gone = run.kept ? [run.reply.id] : [run.reply.id, run.question.id]
    run.th.messages = run.th.messages.filter((m) => !gone.includes(m.id))
    this.#close()
    if (!run.kept) this.#o.onwithdrawn?.(run.th, run.question)
    this.#afterEnd(run.th, false)
  }

  /** Handles a queued message once the chat has closed: send after complete, else return to composer. */
  #afterEnd(th: LessonThread, complete: boolean) {
    const item = th.queued
    if (!item) return
    if (!complete || this.#o.gone?.(th)) return this.#putBack(th)
    th.queued = null
    queueMicrotask(() => void this.#drain(th, item))
  }

  /** The queued message goes back to the composer; the deletion of a topic can still be undone. */
  #putBack(th: LessonThread, item: QueuedMessage | null = th.queued) {
    if (!item) return
    th.queued = null
    restoreQueued(th, item)
    if (!this.#o.gone?.(th)) this.#o.onqueued?.(th, null)
  }

  async #drain(th: LessonThread, item: QueuedMessage) {
    if (this.#o.gone?.(th)) return this.#putBack(th, item)
    if (this.#o.sendQueued) {
      let sent = false
      try {
        sent = await this.#o.sendQueued(th, item)
      } catch {
        sent = false
      }
      if (!sent) this.#putBack(th, item)
      return
    }
    if (this.phase !== 'idle' || !printable(item.text).trim()) return this.#putBack(th, item)
    this.#o.onqueued?.(th, null)
    void this.send(th, item.text, item.attachment)
  }

  #close() {
    this.#run = null
    this.stopping = false
    this.phase = 'idle'
  }
}
