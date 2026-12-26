// Redrawing one visual of a stored model reply: sends `chat_redraw`, stops it with `chat_cancel`,
// updates the reply in its thread on `ready` (even after switching topics), and keeps the
// earlier/newer toggle choice for the life of this window.
import type { Redraw, RedrawReason } from '../../../lib/bridge/chat'
import { newRequestId, reasonOf, type TutorPort } from '../../../lib/bridge/tutor'
import { chatTurnOf, type LessonThread } from '../state.svelte'

export type RedrawState = 'idle' | 'busy' | 'failed'

export interface RedrawControls {
  state: RedrawState
  canRedraw: boolean
  hasRedraw: boolean
  showing: 'newer' | 'earlier'
  ontoggle: () => void
  onredraw: (reason: RedrawReason) => void
  onstop: () => void
}

export interface RedrawFlowOptions {
  port: () => TutorPort | null
}

interface Run {
  requestId: string
  stopping: boolean
}

const keyOf = (messageId: string, index: number) => `${messageId}:${index}`

export class RedrawFlow {
  #states: Record<string, RedrawState> = $state({})
  /** Tracks which redraw object the learner switched away from (to view the earlier drawing). */
  #earlierFor: Record<string, Redraw | undefined> = $state({})
  /** The reply that got a new drawing last: said to a screen reader. */
  drawn: string | null = $state(null)
  readonly #runs = new Map<string, Run>()
  readonly #o: RedrawFlowOptions

  constructor(o: RedrawFlowOptions) {
    this.#o = o
  }

  stateOf(messageId: string, index: number): RedrawState {
    return this.#states[keyOf(messageId, index)] ?? 'idle'
  }

  showingEarlier(messageId: string, index: number, redraw: Redraw): boolean {
    return this.#earlierFor[keyOf(messageId, index)] === redraw
  }

  toggle(messageId: string, index: number, redraw: Redraw): void {
    const k = keyOf(messageId, index)
    this.#earlierFor[k] = this.#earlierFor[k] === redraw ? undefined : redraw
  }

  async start(thread: LessonThread, messageId: string, index: number, reason: RedrawReason): Promise<void> {
    const k = keyOf(messageId, index)
    if (this.#runs.has(k)) return
    const port = this.#o.port()
    if (!port) {
      this.#states[k] = 'failed'
      return
    }
    const requestId = newRequestId('w')
    const run: Run = { requestId, stopping: false }
    this.#runs.set(k, run)
    this.#states[k] = 'busy'
    this.drawn = null

    try {
      const reply = await port.chatRedraw({
        request_id: requestId,
        thread_id: thread.id,
        message_id: messageId,
        index,
        reason,
      })
      if (this.#runs.get(k) !== run) return
      this.#runs.delete(k)
      if (reply.status === 'ready') {
        const turn = chatTurnOf(reply.message)
        const target = thread.messages.find((m) => m.id === messageId)
        if (!target) {
          this.#states[k] = 'idle'
          return
        }
        if (!turn) {
          this.#states[k] = 'failed'
          return
        }
        target.text = reply.message.body
        target.chat = turn
        this.#earlierFor[k] = undefined
        this.#states[k] = 'idle'
        this.drawn = messageId
      } else {
        this.#states[k] = run.stopping || reply.code === 'cancelled' ? 'idle' : 'failed'
      }
    } catch (e) {
      if (this.#runs.get(k) !== run) return
      this.#runs.delete(k)
      this.#states[k] = run.stopping || reasonOf(e) === 'cancelled' ? 'idle' : 'failed'
    }
  }

  stop(messageId: string, index: number): void {
    const k = keyOf(messageId, index)
    const run = this.#runs.get(k)
    if (!run || run.stopping) return
    run.stopping = true
    void this.#o.port()?.chatCancel({ request_id: run.requestId }).catch(() => undefined)
  }
}
