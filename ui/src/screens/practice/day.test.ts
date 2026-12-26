// The Review screen's account of today: counts, the progress line and recent topics.
import { render } from 'svelte/server'
import { describe, expect, it } from 'vitest'
import type { QueueEntry, ReviewQueue, ReviewReceipt } from '../../lib/bridge/wire'
import DaySummary from './DaySummary.svelte'
import { continuous, dayOf, portion, recentThreads, sureWrong, tally } from './day'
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

describe('portion', () => {
  const now = new Date(2026, 11, 23, 21, 0)
  const at = (day: number, hour = 9) => new Date(2026, 11, day, hour, 0).getTime()
  const of = (task: string, correct: boolean, due_utc: number): Answered => ({
    item: { ...item(task), task_view: { title: task.toUpperCase() } } as QueueEntry,
    receipt: { correct, due_utc } as unknown as ReviewReceipt,
    answer: { kind: 'integer', value: 1 },
  })

  it('splits by the date the core gave: back by tomorrow, or later', () => {
    expect(portion([of('a', false, at(24, 23)), of('b', true, at(30)), of('c', true, at(24)), of('d', true, at(25, 0))], now)).toEqual({
      holds: ['B', 'D'],
      tomorrow: ['A', 'C'],
    })
  })

  it('counts a task answered twice by its last answer, and claims nothing for a miss dated later', () => {
    expect(portion([of('a', false, at(24)), of('a', true, at(30)), of('b', false, at(30))], now)).toEqual({ holds: ['A'], tomorrow: [] })
  })
})

describe('sureWrong and DaySummary', () => {
  const at = (day: number) => new Date(2026, 11, day, 9, 0).getTime()
  const entry = (task: string, opts: { correct: boolean; confidence?: number; unknown?: boolean; due?: number }): Answered => ({
    item: { ...item(task), task_view: { title: `Task ${task}`, prompt: `Prompt ${task}` } } as QueueEntry,
    receipt: {
      correct: opts.correct,
      grade: opts.correct ? 'first_try' : 'not_yet',
      feedback: { kind: opts.unknown ? 'not_known' : opts.correct ? 'correct' : 'wrong_value' },
      due_utc: opts.due ?? at(24),
    } as unknown as ReviewReceipt,
    answer: opts.unknown ? { kind: 'unknown' } : { kind: 'integer', value: 1 },
    ...(opts.confidence !== undefined ? { confidence: opts.confidence } : {}),
  })

  it('picks only wrong answers with confidence 4 or 5, never unknown', () => {
    const list = [
      entry('c4', { correct: false, confidence: 4 }),
      entry('c5', { correct: false, confidence: 5 }),
      entry('c3', { correct: false, confidence: 3 }),
      entry('none', { correct: false }),
      entry('right5', { correct: true, confidence: 5 }),
      entry('unk', { correct: false, confidence: 5, unknown: true }),
    ]
    expect(sureWrong(list).map((a) => a.item.task)).toEqual(['c4', 'c5'])
  })

  it('shows sure-wrong items first in DaySummary without repeating them in tomorrow, and hides the heading when empty', () => {
    const listed = [
      entry('a', { correct: false, confidence: 5, due: at(24) }),
      entry('b', { correct: false, confidence: 2, due: at(24) }),
    ]
    const q = queue(2)
    const day = dayOf(q, listed, null)
    const out = render(DaySummary, { props: { q, day, onmore: () => {} } }).body
    expect(out).toContain('data-testid="day-sure"')
    expect(out).toContain('Felt right, worth another look')
    expect(out.indexOf('data-testid="day-sure"')).toBeLessThan(out.indexOf('data-testid="portion-tomorrow"'))
    expect(out).toContain('Task a')
    const tomorrowPart = out.slice(out.indexOf('data-testid="portion-tomorrow"'))
    expect(tomorrowPart).toContain('Task b')
    expect(tomorrowPart).not.toContain('Task a')

    const noSure = dayOf(queue(1), [entry('b', { correct: false, confidence: 2, due: at(24) })], null)
    const outNoSure = render(DaySummary, { props: { q: queue(1), day: noSure, onmore: () => {} } }).body
    expect(outNoSure).not.toContain('data-testid="day-sure"')
    expect(outNoSure).not.toContain('Felt right, worth another look')
  })
})
