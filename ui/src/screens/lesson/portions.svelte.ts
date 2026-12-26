// A long conversation opens at its end: the last messages are there at once, the older ones follow
// in portions until all of them are on the page (search, selection and screen readers need them).
// The words the learner reads stay where they are meanwhile. Only the learner's own topics: a
// built-in one opens at its top, and what stands there is not the conversation.
import { flushSync } from 'svelte'
import type { ChatMessage, LessonThread } from './state.svelte'

/** More than a window shows. */
const TAIL = 8
const STEP = 4

/** The question before each message, by the message's ID. */
export function questionsOf(messages: readonly ChatMessage[]): Map<string, ChatMessage> {
  const out = new Map<string, ChatMessage>()
  let question: ChatMessage | undefined
  for (const m of messages) {
    if (question) out.set(m.id, question)
    if (m.role === 'learner') question = m
  }
  return out
}

/** How far the end of the conversation is below the top of the feed. */
const toEnd = (feed: HTMLElement) =>
  (feed.firstElementChild?.lastElementChild?.getBoundingClientRect().bottom ?? 0) - feed.getBoundingClientRect().top

export class Portions {
  /** The thread that is being filled or is complete; any other one shows its last messages. */
  #thread: LessonThread | null = $state.raw(null)
  #left = $state(0)
  #timer = 0

  /** How many messages at the start of `th` are not on the page yet. */
  left(th: LessonThread): number {
    if (th.topic) return 0
    return this.#thread === th ? this.#left : Math.max(0, th.messages.length - TAIL)
  }

  /** Where the feed stands, to come back to: in an own topic counted from the end, which is there first. */
  place(th: LessonThread, feed: HTMLElement): number {
    return th.topic ? feed.scrollTop : toEnd(feed)
  }

  goTo(th: LessonThread, feed: HTMLElement, place: number) {
    if (th.topic) {
      feed.scrollTop = place
      return
    }
    this.#take(th)
    // The place may be among the older messages: they come first then.
    while (this.#left && feed.scrollTop + toEnd(feed) < place) this.#more()
    feed.scrollTop += toEnd(feed) - place
  }

  /** Brings the rest of `th`, a portion after each frame. `shifted` hears how far each one moved the view. */
  fill(th: LessonThread, feed: HTMLElement, shifted: (by: number) => void = () => {}) {
    clearTimeout(this.#timer)
    this.#take(th)
    // A scroll position is a whole pixel: what is lost in one portion is made up in the next, so a
    // long conversation does not creep.
    let lost = 0
    const step = () => {
      if (this.#thread !== th || !this.#left || !feed.isConnected) return
      const before = toEnd(feed) - lost
      this.#more()
      const top = feed.scrollTop
      feed.scrollTop += toEnd(feed) - before
      shifted(feed.scrollTop - top)
      lost = toEnd(feed) - before
      if (Math.abs(lost) > 1) lost = 0
      if (this.#left) later()
    }
    // After the frame, so that it is painted before the next portion is built.
    const later = () => requestAnimationFrame(() => (this.#timer = window.setTimeout(step)))
    if (this.#left) later()
  }

  /** Everything now: what follows measures the conversation. */
  finish(th?: LessonThread) {
    clearTimeout(this.#timer)
    if (th) {
      if (this.#thread === th && !this.#left) return
      this.#thread = th
      this.#left = 0
      flushSync()
      return
    }
    if (!this.#left) return
    this.#left = 0
    flushSync()
  }

  #take(th: LessonThread) {
    if (this.#thread === th) return
    this.#left = this.left(th)
    this.#thread = th
  }

  #more() {
    this.#left = Math.max(0, this.#left - STEP)
    flushSync()
  }
}
