import { beforeEach, describe, expect, it } from 'vitest'
import { data } from '../../lib/data/app.svelte'
import { freshData, solveTopic } from '../../lib/data/core.fixture'
import type { WebPort } from '../../lib/bridge/webstore'
import { locale } from '../../lib/i18n'
import {
  applyPlacementOrder,
  budget,
  buildWeeks,
  evidenceOf,
  goalLabel,
  matchGoal,
  normalizeGoal,
  orderFor,
  planStore,
  topicDone,
} from './plan.svelte'

let port: WebPort
beforeEach(async () => {
  ;({ port } = await freshData())
})

describe('plan weeks', () => {
  it('derives done, current, next and locked from the learner’s evidence', async () => {
    // Slope fully solved and two of five parabola tasks: evidence from the core's receipts.
    await solveTopic(port, 'slope')
    await solveTopic(port, 'parabola', 2)
    const weeks = buildWeeks(orderFor('Math for robotics', null))
    expect(weeks.map((w) => [w.topic, w.state])).toEqual([
      ['slope', 'done'],
      ['parabola', 'current'],
      ['sine', 'next'],
      ['harmonic', 'locked'],
    ])
    expect(weeks[1].progress).toBeCloseTo(0.4)
    expect(weeks[2].progress).toBeUndefined()
  })

  it('moves passed topics to the end, keeping the order of the rest', () => {
    expect(orderFor('Math for robotics', ['slope', 'sine'])).toEqual(['parabola', 'harmonic', 'slope', 'sine'])
    expect(orderFor('Unknown goal', null)).toEqual([])
  })

  it('keeps history when the goal changes: a done topic stays done in the new path', async () => {
    await solveTopic(port, 'slope')
    const weeks = buildWeeks(orderFor('Algorithms and growth', null))
    expect(weeks.find((w) => w.topic === 'slope')?.state).toBe('done')
    expect(weeks[0].state).toBe('current')
  })

  it('plans 85 % of the week for study', () => {
    expect(budget(4, 30)).toEqual({ total: 120, study: 102, free: 18 })
    expect(budget(5, 45)).toEqual({ total: 225, study: 191, free: 34 })
  })
})

describe('plan store', () => {
  it('applies, undoes once and resets the placement order on apply, all in the core’s plan book', async () => {
    const start = { ...planStore.settings }
    expect(planStore.previous).toBeNull()
    expect(await planStore.applyPlacement(['functions'])).toBe(true)
    expect(planStore.order.at(-1)).toBe('functions')
    // The starting plan became revision 1, the placement revision 2.
    expect(data.plan.revisions.map((r) => r.rev)).toEqual([1, 2])
    await planStore.apply({ goal: 'Physics and electronics', track: 'Physics and electronics', topics: [], days: 5, minutes: 45 })
    expect(planStore.passed).toBeNull()
    expect(planStore.order).toEqual(['slope', 'ohm', 'sine', 'harmonic'])
    expect(planStore.settings).toMatchObject({ days: 5, minutes: 45 })
    expect(await planStore.undo()).toBe(true)
    expect(planStore.order.at(-1)).toBe('functions')
    expect(await planStore.undo()).toBe(true)
    expect(planStore.settings).toEqual(start)
    expect(planStore.previous).toBeNull()
    expect(await planStore.undo()).toBe(false) // nothing left to undo
    // Stored: a restart reads the same book.
    expect((await port.planGet()).active).toBe(1)
  })
})

describe('free-text goals (D-61)', () => {
  it('normalizes spaces and matches a built-in goal in any letter case', () => {
    expect(normalizeGoal('  Pass   calculus  I ')).toBe('Pass calculus I')
    expect(matchGoal('  algorithms AND   growth')).toEqual({ kind: 'known', goal: 'Algorithms and growth' })
  })

  it('offers only the built-in topics whose words appear in the goal, none when nothing matches', () => {
    const closest = (goal: string) => {
      const m = matchGoal(goal)
      return m.kind === 'new' ? m.closest : null
    }
    expect(closest('Learn conversational Spanish')).toEqual([])
    expect(closest('Pass calculus I')).toEqual([])
    expect(closest('Read Python code')).toEqual([])
    expect(closest('Binary search practice')).toEqual(['binary-search'])
    expect(closest('voltage and resistance')).toEqual(['ohm'])
    // Same matcher as the start screen: one stray title word is not a match.
    expect(closest('Motion pictures')).toEqual([])
  })

  it('weeks come from the track or the kept topics, so a typed goal can hold topics or none at all', async () => {
    expect(orderFor('', null)).toEqual([])
    expect(orderFor('', null, ['sine', 'ohm'])).toEqual(['sine', 'ohm'])
    expect(orderFor('', ['sine'], ['sine', 'ohm'])).toEqual(['ohm', 'sine'])
    expect(buildWeeks([])).toEqual([])
    const start = { ...planStore.settings }
    await planStore.apply({ goal: 'Voltage at home', track: '', topics: ['ohm'], days: 4, minutes: 30 })
    expect(planStore.startingPoint).toBe(true)
    expect(planStore.order).toEqual(['ohm'])
    await planStore.apply({ goal: 'Learn conversational Spanish', track: '', topics: [], days: 4, minutes: 30 })
    expect(planStore.startingPoint).toBe(true)
    expect(planStore.weeks).toEqual([])
    expect(planStore.current).toBeUndefined()
    await planStore.undo()
    expect(planStore.settings.topics).toEqual(['ohm'])
    // The placement preview of a goal of the learner's own lists its kept topics (review finding).
    await planStore.apply({ goal: 'Voltage at home', track: '', topics: ['ohm', 'sine'], days: 4, minutes: 30 })
    expect(planStore.placementWeeks(['ohm']).map((w) => w.topic)).toEqual(['sine', 'ohm'])
    await planStore.apply(start)
    expect(planStore.startingPoint).toBe(false)
  })
})

describe('review findings', () => {
  it('a topic without steps is not done (finding 4)', () => {
    const none = { stepsDone: 0, stepsTotal: 0, attempts: 0, assisted: false }
    expect(topicDone(none)).toBe(false)
    expect(topicDone({ stepsDone: 5, stepsTotal: 5, attempts: 1, assisted: false })).toBe(true)
  })

  it('a placement with nothing passed is not a plan change (finding 5)', async () => {
    const before = planStore.previous
    expect(applyPlacementOrder([])).toBe(false)
    expect(await planStore.applyPlacement([])).toBe(false)
    expect(planStore.passed).toBeNull()
    expect(planStore.previous).toBe(before)
    expect(data.plan.revisions).toEqual([])
  })

  it('a topic solved in a lesson counts the same in the lesson footer and the plan (polish review)', async () => {
    const order = ['slope', 'sine', 'parabola', 'harmonic'] as const
    await solveTopic(port, 'slope')
    await solveTopic(port, 'parabola', 2)
    expect(topicDone(evidenceOf('sine'))).toBe(false)
    await solveTopic(port, 'sine')
    expect(topicDone(evidenceOf('sine'))).toBe(true)
    expect(buildWeeks([...order]).map((w) => w.state)).toEqual(['done', 'done', 'current', 'next'])
  })
})

describe('plan store: the graph waits for a change in progress (review 04ui L3)', () => {
  it('L3: ensureStored waits for a change that is storing the plan and then says yes', async () => {
    expect(data.plan.active).toBeNull()
    const applying = planStore.apply({ goal: 'Physics and electronics', track: 'Physics and electronics', topics: [], days: 5, minutes: 45 })
    expect(planStore.busy).toBe(true)
    // The graph opens while the change runs: not a failure, the plan is stored by the change.
    const stored = planStore.ensureStored()
    expect(await applying).toBe(true)
    expect(await stored).toBe(true)
    expect(data.plan.active).not.toBeNull()
  })

  it('L3: ensureStored stores the starting plan when nothing else is running', async () => {
    expect(data.plan.active).toBeNull()
    expect(await planStore.ensureStored()).toBe(true)
    expect(data.plan.active).not.toBeNull()
  })
})

describe('the name of a built-in goal', () => {
  it('is said in the language on screen and still matches its track', () => {
    locale.set('ru')
    try {
      expect(goalLabel('Math for robotics')).toBe('Математика для робототехники')
      expect(goalLabel('Stop guessing')).toBe('Stop guessing')
      expect(matchGoal('математика для  робототехники')).toEqual({ kind: 'known', goal: 'Math for robotics' })
      expect(matchGoal('math for robotics')).toEqual({ kind: 'known', goal: 'Math for robotics' })
    } finally {
      locale.set('en')
    }
  })
})
