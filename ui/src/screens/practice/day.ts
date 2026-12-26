// What the Review screen says about today, worked out from the core's queue and the answers this
// window has seen. Pure: nothing here reads the clock or grades.
import { commonOther, otherOf, type Other } from '../../lib/data/task-text'
import { stripMarks } from '../../lib/ui/meaning'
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

/** Wrong answers the learner felt sure about (confidence 4 or 5; never "I don't know"). */
export function sureWrong(listed: readonly Answered[]): Answered[] {
  const last = new Map(listed.map((a) => [`${a.item.pack}/${a.item.task}`, a]))
  return [...last.values()].filter(
    (a) =>
      !a.receipt.correct &&
      a.answer.kind !== 'unknown' &&
      a.receipt.feedback?.kind !== 'not_known' &&
      a.confidence !== undefined &&
      a.confidence >= 4,
  )
}

/**
 * The portion in words: which tasks hold longer and which are back by tomorrow, by the date the
 * core gave each answer. A task answered twice counts by its last answer.
 */
export function portion(listed: readonly Answered[], now: Date): { holds: string[]; tomorrow: string[] } {
  const { holds, tomorrow } = split(listed, now)
  const names = (list: Answered[]) => list.map((a) => stripMarks(a.item.task_view.title))
  return { holds: names(holds), tomorrow: names(tomorrow) }
}

/** What is different when tomorrow's tasks come back, when they all agree. */
export function tomorrowOther(listed: readonly Answered[], now: Date): Other {
  return commonOther(split(listed, now).tomorrow.map((a) => otherOf(a.item.task_view)))
}

function split(listed: readonly Answered[], now: Date): { holds: Answered[]; tomorrow: Answered[] } {
  const last = new Map(listed.map((a) => [`${a.item.pack}/${a.item.task}`, a]))
  // The end of tomorrow by the learner's calendar.
  const limit = new Date(now.getFullYear(), now.getMonth(), now.getDate() + 2).getTime()
  const out = { holds: [] as Answered[], tomorrow: [] as Answered[] }
  for (const a of last.values()) {
    if (a.receipt.due_utc < limit) out.tomorrow.push(a)
    else if (a.receipt.correct) out.holds.push(a)
  }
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
