// Idempotent submission (docs/ui-data.md, "Idempotent submit"). A client event id is made
// once per submission and kept until the host has answered: a second click while the first
// call runs does nothing, and a retry of the same answer after an error sends the same id,
// so the host replays the attempt it may already have recorded instead of adding another.
// Once graded, the same unchanged answer is not sent again (acceptance 02-3: the second click
// of a double click arrived after the first reply and recorded the answer twice); a changed
// answer, a new task or `reset()` allows the next submission.

/** A fresh client event id: `e-` and 24 hex digits (core `ClientEventId`). */
export function newEventId(): string {
  const bytes = crypto.getRandomValues(new Uint8Array(12))
  return `e-${Array.from(bytes, (b) => b.toString(16).padStart(2, '0')).join('')}`
}

export class SubmitGate {
  #inflight = false
  #pending: { key: string; event: string } | null = null
  #graded: string | null = null
  // Bumped by reset() and forget(): a reply that arrives after them marks nothing.
  #epoch = 0
  readonly #newId: () => string

  constructor(newId: () => string = newEventId) {
    this.#newId = newId
  }

  /** True while a submission is on its way. */
  get busy(): boolean {
    return this.#inflight
  }

  /** The event id a submission of `key` (the answer, serialized) uses now. */
  eventFor(key: string): string {
    if (this.#pending?.key !== key) this.#pending = { key, event: this.#newId() }
    return this.#pending.event
  }

  /** True when `same` names the answer graded last (nothing to send). */
  graded(same: string): boolean {
    return this.#graded === same
  }

  /**
   * Sends one submission. Returns null without calling `send` while another is in flight or
   * when `same` (the answer alone, without fields that clear after a verdict, such as
   * evidence) was graded last. On success the event is spent; on error it is kept for a
   * retry of the same answer.
   */
  async run<R>(key: string, send: (event: string) => Promise<R>, same: string = key): Promise<R | null> {
    if (this.#inflight || this.#graded === same) return null
    this.#inflight = true
    // Another answer is on its way: the one graded before may be sent again later.
    this.#graded = null
    const epoch = this.#epoch
    const event = this.eventFor(key)
    try {
      const out = await send(event)
      if (this.#pending?.event === event) this.#pending = null
      if (epoch === this.#epoch) this.#graded = same
      return out
    } finally {
      this.#inflight = false
    }
  }

  /** Forgets a kept event and the graded answer (a new task or session starts). */
  reset() {
    this.#pending = null
    this.forget()
  }

  /** Forgets the graded answer only (the question changed, e.g. new lab numbers); a kept event stays for a retry. */
  forget() {
    this.#epoch++
    this.#graded = null
  }
}
