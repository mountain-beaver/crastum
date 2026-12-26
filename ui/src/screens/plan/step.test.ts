import { beforeEach, describe, expect, it, vi } from 'vitest'
import { content } from '../../lib/bridge/content'
import { freshData, solveTopic } from '../../lib/data/core.fixture'
import type { WebPort } from '../../lib/bridge/webstore'
import type { PlanId } from '../../lib/demo'
import { LESSON_IDS } from '../../lib/lessons/registry'
import { keepStartGoal, planStore, settingsOf } from './plan.svelte'
import { after } from './step'

let port: WebPort
beforeEach(async () => {
  ;({ port } = await freshData())
})

describe('the goals made of lessons', () => {
  it.each([
    ['How a neural network learns', 17],
    ['Calculus from the start', 5],
    ['Algorithms', 4],
  ])('%s lists built-in lessons, each after what it builds on', (goal, count) => {
    const track = content.planTracks()[goal]
    expect(track).toHaveLength(count)
    track.forEach((id, i) => {
      expect(LESSON_IDS).toContain(id)
      for (const before of content.topicRequires(id)) expect(track.indexOf(before), `${id} after ${before}`).toBeLessThan(i)
      for (const before of content.topicRequires(id)) expect(track).toContain(before)
    })
  })

  it('starts a new learner with the neural network goal', () => {
    expect(planStore.settings.goal).toBe('How a neural network learns')
    expect(planStore.order[0]).toBe('functions')
  })

  it('leaves who worked only in the first goal with it', async () => {
    await solveTopic(port, 'slope')
    expect(planStore.settings.goal).toBe('Math for robotics')
  })

  it('does not swap the starting goal after an answer elsewhere', async () => {
    const kept = new Map<string, string>()
    const localStorage = { getItem: (k: string) => kept.get(k) ?? null, setItem: (k: string, v: string) => void kept.set(k, v) }
    vi.stubGlobal('window', { localStorage })
    try {
      keepStartGoal()
      await solveTopic(port, 'slope')
      keepStartGoal()
      expect(planStore.settings.goal).toBe('How a neural network learns')
    } finally {
      vi.unstubAllGlobals()
    }
  })

  it('takes an own goal with the name of a built-in one for what it is', () => {
    const constraints = { days_per_week: 4, minutes_per_session: 30, weeks: 1 }
    const plan = (ids: string[]) => ({ goal: 'Algorithms', constraints, placed: [], nodes: ids.map((id) => ({ id, title: id, requires: [], minutes: 60 })) })
    expect(settingsOf(plan(['own-goal'])).settings).toMatchObject({ track: '', topics: [] })
    expect(settingsOf(plan(['binary-search'])).settings).toMatchObject({ track: '', topics: ['binary-search'] })
    expect(settingsOf(plan(['complexity', 'recursion', 'hash-table', 'graphs'])).settings.track).toBe('Algorithms')
  })

  it('keeps a saved goal of the first kind', async () => {
    await planStore.apply({ goal: 'Physics and electronics', track: 'Physics and electronics', topics: [], days: 4, minutes: 30 })
    expect(planStore.order).toEqual(['slope', 'ohm', 'sine', 'harmonic'])
  })
})

describe('what follows a lesson', () => {
  const order: PlanId[] = ['functions', 'derivative', 'chain-rule']
  const open = (...ids: string[]) => (id: PlanId) => ids.includes(id)

  it('is the first step of the goal with something new, never the lesson on screen or a done one', () => {
    expect(after('derivative', order, open('derivative', 'chain-rule'))).toEqual({ kind: 'step', id: 'chain-rule' })
  })

  it('is left to the lesson’s text without a goal of built-in steps', () => {
    expect(after('derivative', [], open('functions'))).toEqual({ kind: 'none' })
  })

  it('says all is done when no step has anything new', () => {
    expect(after('derivative', order, open())).toEqual({ kind: 'done' })
  })

  it('offers nothing when only the lesson on screen is left', () => {
    expect(after('derivative', order, open('derivative'))).toEqual({ kind: 'here' })
  })
})
