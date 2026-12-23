// What the Review screen says about today, worked out from the core's queue and the answers this
// window has seen. Pure: nothing here reads the clock or grades.
import type { QueueEntry, ReviewQueue } from '../../lib/bridge/wire'
import { outcomeOf, type Answered, type Outcome } from './review.svelte'

/** One item of today on the progress line: an outcome, or how far the day has come to it. */
export type Segment = Outcome | 'counted' | 'current' | 'queued'

export interface Day {
  /** Position of the item on screen (the last answered one once nothing is left), of `total`. */
  n: number
  total: number
  done: number
  /** Items still to answer, the one on screen included. */
  waiting: number
  /** Answers the core counts whose results this window does not hold (given before a reload). */
  earlier: number
  /** Today's answers this window can show, oldest first. */
  listed: readonly Answered[]
  segments: Segment[]
}

const same = (a: QueueEntry, b: QueueEntry) => a.pack === b.pack && a.task === b.task && a.kind === b.kind

/**
 * `answered` is the verdict on screen: the core already counts it, but the queue read before it
 * still holds its item, which is not counted twice.
 */
export function dayOf(q: ReviewQueue, history: readonly Answered[], answered: Answered | null): Day {
  const done = q.answered_today
  const waiting = q.items.filter((i) => !answered || !same(i, answered.item)).length
  const listed = done > 0 ? history.slice(-done) : []
  const earlier = done - listed.length
  const segments: Segment[] = [
    ...Array<Segment>(earlier).fill('counted'),
    ...listed.map((a) => outcomeOf(a.receipt)),
    ...Array.from({ length: waiting }, (_, i): Segment => (i === 0 && !answered ? 'current' : 'queued')),
  ]
  return { n: answered || waiting === 0 ? done : done + 1, total: done + waiting, done, waiting, earlier, listed, segments }
}

export function tally(listed: readonly Answered[]): Record<Outcome, number> {
  const out: Record<Outcome, number> = { first: 0, picked: 0, transfer: 0, again: 0 }
  for (const a of listed) out[outcomeOf(a.receipt)]++
  return out
}

/** Below this width (px) a segment cannot be told apart from its neighbour. */
export const MIN_SEGMENT = 6

/** Many items on a narrow screen: one continuous line instead of segments. */
export function continuous(total: number, width: number, gap = 2): boolean {
  return width > 0 && total > 0 && (width - gap * (total - 1)) / total < MIN_SEGMENT
}

/** The topics with the latest activity, newest first (untouched ones are not offered). */
export function recentThreads<T extends { updatedUtc: number | null }>(threads: readonly T[], max = 3): T[] {
  return threads
    .filter((th) => th.updatedUtc !== null)
    .sort((a, b) => b.updatedUtc! - a.updatedUtc!)
    .slice(0, max)
}
