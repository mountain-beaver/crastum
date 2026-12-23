// The Review screen's account of today: counts, the progress line and recent topics.
import { describe, expect, it } from 'vitest'
import type { QueueEntry, ReviewQueue, ReviewReceipt } from '../../lib/bridge/wire'
import { continuous, dayOf, recentThreads, tally } from './day'
import type { Answered } from './review.svelte'

const item = (task: string): QueueEntry => ({ pack: 'atlas.slope', task, kind: 'review' as QueueEntry['kind'] }) as QueueEntry
const answered = (task: string, correct: boolean, grade = 'first_try'): Answered => ({
  item: item(task),
  receipt: { correct, grade } as unknown as ReviewReceipt,
  answer: { kind: 'integer', value: 1 },
})
const queue = (answered_today: number, ...tasks: string[]): ReviewQueue => ({
  items: tasks.map(item),
  answered_today,
  remaining_today: 20 - answered_today,
  held_back: 0,
  limit: 20,
  next_due_utc: null,
})

describe('dayOf', () => {
  it('starts at the first of a queue of one', () => {
    const d = dayOf(queue(0, 'a'), [], null)
    expect([d.n, d.total, d.waiting]).toEqual([1, 1, 1])
    expect(d.segments).toEqual(['current'])
  })

  it('does not count the answered item twice while its verdict is on screen', () => {
    const a = answered('a', false)
    const d = dayOf(queue(1, 'a', 'b'), [a], a)
    expect([d.n, d.total, d.waiting]).toEqual([1, 2, 1])
    expect(d.segments).toEqual(['again', 'queued'])
  })

  it('keeps answers from before a reload as counted, without an outcome', () => {
    const d = dayOf(queue(3, 'd'), [answered('c', true, 'weak_first_try')], null)
    expect([d.n, d.total, d.earlier]).toEqual([4, 4, 2])
    expect(d.segments).toEqual(['counted', 'counted', 'picked', 'current'])
  })

  it('stays at the last item once nothing is left, and is empty on an empty day', () => {
    const last = dayOf(queue(2), [answered('a', true), answered('b', true, 'delayed_transfer')], null)
    expect([last.n, last.total]).toEqual([2, 2])
    expect(last.segments).toEqual(['first', 'transfer'])
    expect(dayOf(queue(0), [answered('a', true)], null).listed).toEqual([])
  })

  it('counts outcomes', () => {
    const list = [answered('a', true), answered('b', false), answered('c', false), answered('d', true, 'weak_first_try')]
    expect(tally(list)).toEqual({ first: 1, picked: 1, transfer: 0, again: 2 })
  })
})

describe('the progress line', () => {
  it('falls back to one line when segments would be narrower than 6 px', () => {
    expect(continuous(40, 393)).toBe(false)
    expect(continuous(60, 393)).toBe(true)
    expect(continuous(1, 0)).toBe(false)
  })
})

describe('recentThreads', () => {
  it('offers the latest touched topics only', () => {
    const th = [1, null, 5, 3, 4].map((updatedUtc, id) => ({ id, updatedUtc }))
    expect(recentThreads(th).map((x) => x.id)).toEqual([2, 4, 3])
  })
})
