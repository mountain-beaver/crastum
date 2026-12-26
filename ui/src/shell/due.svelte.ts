// The count next to Review: how many cards today's queue holds (the core decides, FSRS-6).
// Read at start, when the learner leaves or opens Review, and every few minutes; on the
// Review screen it follows the queue shown there.
import { localDayStart } from '../lib/format'
import { data } from '../lib/data/app.svelte'
import { review } from '../screens/practice/review.svelte'

const REFRESH_MS = 5 * 60_000

class Due {
  #count = $state(0)
  #readAt = 0

  get count(): number {
    return this.#count
  }

  async refresh() {
    this.#readAt = data.now
    const q = await data.call((p) => p.reviewQueue({ day_start_utc: localDayStart(new Date(Date.now())) }), { quiet: true })
    if (q) this.#count = q.items.length
  }

  /** Called on every clock tick: reads again when the count is a few minutes old. */
  tick() {
    if (data.now - this.#readAt >= REFRESH_MS) void this.refresh()
  }

  /** The Review screen has read its queue again. */
  follow() {
    if (review.queue) this.#count = review.queue.items.length
  }
}

export const due = new Due()
