import { beforeEach, describe, expect, it } from 'vitest'
import { freshData } from '../../lib/data/core.fixture'
import { exampleGoal } from '../plan/goals'
import { fitting, planStep, threadSubject } from './next'

beforeEach(async () => {
  await freshData()
})

describe('what fits next', () => {
  it('names the step as the plan does: the topic, never one of its tasks', () => {
    const example = exampleGoal([], [])
    const planned = planStep([], '', example, true)!
    expect(planned.step).toBe(example.steps.find((s) => s.state === 'next'))
    expect(planStep([{ ...example, id: 'g' }], 'g', null, true)).toMatchObject({ own: true, goal: { id: 'g' } })
    expect(planStep([], '', null, true)).toBeNull()
  })

  it('takes the colour of a card from its subject', () => {
    expect(threadSubject('t-ohm')).toBe('physics')
    expect(threadSubject('t-binary-search')).toBe('computing')
    expect(threadSubject('t-derivative')).toBe('mathematics')
    expect(threadSubject('t-gone')).toBe('other')
  })

  it('keeps four cards in their order, the next step among them', () => {
    const cards = ['sine', 'parabola', 'slope', 'solids', 'derivative'].map((id) => ({ id }))
    expect(fitting(cards, 'sine').map((c) => c.id)).toEqual(['sine', 'parabola', 'slope', 'derivative'])
    expect(fitting(cards, 'solids').map((c) => c.id)).toEqual(['sine', 'parabola', 'slope', 'solids'])
    expect(fitting(cards.slice(0, 3), undefined)).toHaveLength(3)
  })
})
