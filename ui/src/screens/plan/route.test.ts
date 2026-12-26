import { beforeEach, describe, expect, it } from 'vitest'
import { data, threadIdOf } from '../../lib/data/app.svelte'
import { freshData, solveTopic } from '../../lib/data/core.fixture'
import type { SkillRow } from '../../lib/bridge/places'
import type { WebPort } from '../../lib/bridge/webstore'
import { exampleGoal } from './goals'
import { planStore } from './plan.svelte'
import { route, type StepFacts } from './route'

/** The marks of the core's table (crates/core/tests/places.rs): "b<a:g". */
function facts(text: string): StepFacts {
  const [head, mark] = text.split(':')
  const [id, requires = ''] = head.split('<')
  const skill = (firm: SkillRow['firm'], due: boolean) => [{ firm, due }]
  const skills = { h: skill(3, false), d: skill(4, true), g: skill(1, false), G: skill(1, true), p: skill(2, false), P: skill(2, true), n: skill(0, false) }[mark]
  return { id, requires: requires.split(',').filter(Boolean), known: mark === 'k', opened: !['', 'k'].includes(mark), skills: skills ?? [] }
}

describe('route mirrors the core', () => {
  it.each([
    ['a: b<a: c<b:', 'next planned planned', 'order'],
    ['a:', 'next', 'order'],
    ['a:o b<a:', 'next planned', 'order'],
    ['a:k b<a: c<a:', 'settled next planned', 'order'],
    ['a:h b<a:', 'settled next', 'order'],
    ['a:d b<a:', 'review next', 'order'],
    ['a: b:g', 'planned next', 'gap'],
    ['a:k b<a:G c:', 'settled next planned', 'gap'],
    ['a: b<a:g', 'next learning', 'prerequisite'],
    ['a: b<a:G', 'next review', 'prerequisite'],
    ['x: a: b<a:o', 'planned next learning', 'prerequisite'],
    ['x: a: b<a: c<b:o', 'planned next planned learning', 'prerequisite'],
    ['a:h b: c<a,b:o', 'settled next learning', 'prerequisite'],
    ['x: a: b<a:k c<b:o', 'next planned settled learning', 'order'],
    ['a:k', 'settled', null],
    ['a:h b<a:k', 'settled settled', null],
    ['a:d', 'review', null],
    ['a:p b<a:', 'learning next', 'order'],
    ['a:p b<a: c<b:', 'learning next planned', 'order'],
    ['a:p b:', 'learning next', 'order'],
    ['a:p b<a:g', 'learning next', 'gap'],
    ['a:P b<a:', 'next planned', 'order'],
    ['a:g b<a:', 'next planned', 'gap'],
    ['a:n b<a:', 'next planned', 'order'],
    ['x: a: b<a:p', 'planned next learning', 'prerequisite'],
    ['a:p', 'learning', null],
    ['a:h b<a:p c<b:k', 'settled learning settled', null],
    ['a:d b<a:p', 'review learning', null],
  ])('%s', (steps, states, reason) => {
    const got = route(steps.split(' ').map(facts))
    expect([got.states.join(' '), got.reason]).toEqual([states, reason])
  })

  it('does not call a topic with one unsettled skill settled', () => {
    const mixed: StepFacts = { id: 'a', requires: [], known: false, opened: true, skills: [{ firm: 3, due: false }, { firm: 2, due: false }] }
    // It has passed for now, so it is not chosen again either.
    expect(route([mixed])).toEqual({ states: ['learning'], reason: null })
  })

  it('needs every skill of a step to pass for now', () => {
    const after: StepFacts = { id: 'b', requires: ['a'], known: false, opened: false, skills: [] }
    for (const bad of [{ firm: 1, due: false }, { firm: 2, due: true }, { firm: 0, due: false }] as const) {
      const step: StepFacts = { id: 'a', requires: [], known: false, opened: true, skills: [{ firm: 2, due: false }, bad] }
      expect(route([step, after]).states).toEqual(['next', 'planned'])
    }
  })
})

describe('the built-in plan', () => {
  let port: WebPort
  beforeEach(async () => {
    ;({ port } = await freshData())
    await planStore.apply({ goal: 'Math for robotics', track: 'Math for robotics', topics: [], days: 4, minutes: 30 })
  })

  const skills = () => port.places.skillList({ day_start_utc: new Date(new Date().setHours(0, 0, 0, 0)).getTime() })
  const holding = (rows: SkillRow[]) => rows.map((k) => ({ ...k, firm: 3 as const, due: false }))

  it('goes on from a topic solved today without settling it, and settles it once its skills hold', async () => {
    const [first, second] = exampleGoal([], []).steps.map((s) => s.id)
    await solveTopic(port, first)
    expect(data.threadSummary(threadIdOf(first))).toBeDefined()
    const today = await skills()
    expect(today.length).toBeGreaterThan(0)
    const solved = exampleGoal([], today)
    expect(solved.steps.filter((s) => s.state === 'settled')).toEqual([])
    expect(solved.steps[0].state).toBe('learning')
    expect(solved.steps.find((s) => s.state === 'next')?.id).toBe(second)

    const later = exampleGoal([], holding(today))
    expect(later.steps[0].state).toBe('settled')
    expect(later.steps.find((s) => s.state === 'next')?.id).toBe(second)
    expect(exampleGoal([], holding(today).map((k) => ({ ...k, due: true }))).steps[0].state).toBe('review')
    expect(exampleGoal([first], today).steps[0]).toMatchObject({ known: true, state: 'settled' })
    // Where nothing computes skills, solved tasks still count as before.
    expect(exampleGoal([], null).steps[0].state).toBe('settled')
  })
})
