import { describe, expect, it } from 'vitest'
import type { PlanId } from '../../lib/demo'
import { opensNextTopics } from './view'

describe('opensNextTopics', () => {
  const reqs: Partial<Record<PlanId, readonly PlanId[]>> = {
    derivative: ['functions'],
    vectors: ['functions'],
    exponential: ['functions'],
    probability: ['functions'],
    'chain-rule': ['derivative'],
    parabola: ['slope'],
    ohm: ['slope'],
  }
  const requiresOf = (id: PlanId) => reqs[id] ?? []
  const titleOf = (id: PlanId) => `Title:${id}`

  it('returns direct dependents in candidate order, capped at 3 names', () => {
    const candidates: PlanId[] = ['functions', 'derivative', 'vectors', 'exponential', 'probability', 'derivative']
    expect(opensNextTopics('functions', candidates, requiresOf, titleOf)).toEqual([
      'Title:derivative',
      'Title:vectors',
      'Title:exponential',
    ])
  })

  it('returns empty array when no topic requires it or id is null', () => {
    const candidates: PlanId[] = ['functions', 'derivative', 'chain-rule']
    expect(opensNextTopics('chain-rule', candidates, requiresOf, titleOf)).toEqual([])
    expect(opensNextTopics(null, candidates, requiresOf, titleOf)).toEqual([])
  })
})
