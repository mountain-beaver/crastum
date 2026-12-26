// Toast queue. `toast.status(text)` for confirmations (role=status, polite, auto-dismiss),
// `toast.alert(text, action?)` for failures (role=alert, stays until dismissed or acted on).
// Rendered by Toaster.svelte inside the main column: bottom centre above the footer,
// never over navigation (D6, I14). The live regions stay mounted (E8).
// The status toast does not leave while the pointer rests on it or focus is inside it: its timer
// pauses, then resumes with the time it had left, at least MIN_REST_MS. A status toast only
// confirms what the screen already shows, and its action has a lasting twin (Undo in the plan
// header); a message the learner must read to go on is an alert, which has no timer (WCAG 2.2.1).

export interface ToastAction {
  label: string
  run: () => void
}

export interface ToastItem {
  id: number
  tone: 'status' | 'alert'
  text: string
  action?: ToastAction
}

export const STATUS_MS = 5000
/** Time a paused status toast still stays after the pointer or focus has left it. */
export const MIN_REST_MS = 2000

export type HoldReason = 'hover' | 'focus'

class Toasts {
  status: ToastItem | null = $state(null)
  alert: ToastItem | null = $state(null)
  /** A failure that goes on (the data is not being saved): no later alert takes its place. */
  kept: ToastItem | null = $state(null)
  #seq = 0
  #timer: ReturnType<typeof setTimeout> | undefined
  /** Time left for the status toast, and when its timer last started. */
  #left = STATUS_MS
  #since = 0
  #holds = new Set<HoldReason>()

  show(text: string, opts: { tone?: 'status' | 'alert'; action?: ToastAction; keep?: boolean } = {}) {
    const item: ToastItem = { id: ++this.#seq, tone: opts.keep ? 'alert' : (opts.tone ?? 'status'), text, action: opts.action }
    if (opts.keep) {
      this.kept = item
      if (this.alert?.text === text) this.alert = null
    } else if (item.tone === 'alert') {
      // The kept notice already says it.
      if (this.kept?.text === text) return this.kept.id
      this.alert = item
    } else {
      // A new toast is a new element: the pointer and focus have not reached it yet.
      this.#holds.clear()
      this.status = item
      this.#left = STATUS_MS
      this.#schedule()
    }
    return item.id
  }

  dismiss(id: number) {
    if (this.status?.id === id) {
      clearTimeout(this.#timer)
      this.#holds.clear()
      this.status = null
    }
    if (this.alert?.id === id) this.alert = null
    if (this.kept?.id === id) this.kept = null
  }

  /** The pointer or focus is on status toast `id`: it stays until every hold is released. */
  hold(id: number, reason: HoldReason) {
    if (this.status?.id !== id) return
    if (this.#holds.size === 0) {
      clearTimeout(this.#timer)
      this.#left -= Date.now() - this.#since
    }
    this.#holds.add(reason)
  }

  release(id: number, reason: HoldReason) {
    if (this.status?.id !== id || !this.#holds.delete(reason) || this.#holds.size > 0) return
    this.#left = Math.max(this.#left, MIN_REST_MS)
    this.#schedule()
  }

  #schedule() {
    clearTimeout(this.#timer)
    const id = this.status?.id
    if (id === undefined || this.#holds.size > 0) return
    this.#since = Date.now()
    this.#timer = setTimeout(() => this.dismiss(id), this.#left)
  }
}

export const toast = new Toasts()
