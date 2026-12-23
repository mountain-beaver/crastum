import { describe, expect, it } from 'vitest'
import type { InputSpec } from '../../lib/bridge/wire'
import type { TopicEvidence } from '../../lib/demo'
import { answerText, routeGroups, statusText, topicStatus } from './view'

const ev = (stepsDone: number, attempts = stepsDone): TopicEvidence => ({ stepsDone, stepsTotal: 5, attempts, assisted: false })
const nothingDone = () => false

describe('topic state', () => {
  it('says solved, how far, or what it waits for', () => {
    expect(topicStatus(ev(5), [], nothingDone)).toEqual({ kind: 'done' })
    expect(statusText(topicStatus(ev(2), ['slope'], nothingDone))).toBe('2 of 5 solved')
    expect(topicStatus(ev(0, 1), ['slope'], nothingDone)).toEqual({ kind: 'started' })
    expect(statusText(topicStatus(ev(0), ['slope'], nothingDone))).toBe('After Slope of a line')
    expect(topicStatus(ev(0), ['slope'], () => true)).toEqual({ kind: 'new' })
  })
})

describe('route weeks', () => {
  const stop = (topic: 'slope' | 'sine' | 'ohm', from: number | null, to = from) => ({ topic, done: from === null, from, to })

  it('lists what is finished first, then the weeks topics start in', () => {
    const groups = routeGroups([stop('sine', 1, 2), stop('slope', null), stop('ohm', 2)])
    expect(groups.map((g) => [g.week, g.stops.map((s) => s.topic)])).toEqual([
      [null, ['slope']],
      [1, ['sine']],
      [2, ['ohm']],
    ])
    expect(routeGroups([stop('sine', 1), stop('ohm', 1)])).toHaveLength(1)
    expect(routeGroups([])).toEqual([])
  })
})

describe('a past answer', () => {
  const choice: InputSpec = { kind: 'choice', options: [{ key: 'k1', text: 'Left half' }] }

  it('names options by their words, never by their keys', () => {
    expect(answerText({ kind: 'choice', key: 'k1' }, choice, {})).toBe('Left half')
    const composite: InputSpec = { kind: 'composite', parts: [{ name: 'side', label: 'Side', input: choice }] }
    expect(answerText({ kind: 'composite', parts: { side: { kind: 'choice', key: 'k1' } } }, composite, {})).toBe('Left half')
  })
})
