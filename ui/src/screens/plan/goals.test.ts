import { describe, expect, it } from 'vitest'
import type { Goal, GoalStep, SkillRow } from '../../lib/bridge/places'
import { displayGoal, links, movable, nextReview, question, removeStep } from './goals'
import { alongEdge, goalLayout } from './layout'

function step(id: string, ...requires: string[]): GoalStep {
  return { id, title: id, about: 'Find the slope', minutes: 20, requires, known: false, state: 'planned', thread_id: null }
}
const steps = [step('a'), step('b', 'a'), step('c', 'a'), step('d', 'a', 'b', 'c')]
const goal: Goal = { id: 'g', name: 'Math', subject: 'mathematics', about: '', folder_id: null, created_utc: 0, reason: null, steps }

describe('goal route', () => {
  it('only exchanges independent neighbours', () => {
    expect(movable(steps, 0, -1)).toBe(false)
    expect(movable(steps, 0, 1)).toBe(false)
    expect(movable(steps, 1, 1)).toBe(true)
    expect(movable(steps, 2, -1)).toBe(true)
    expect(movable(steps, 3, -1)).toBe(false)
    expect(movable(steps, 3, 1)).toBe(false)
  })

  it('keeps the prerequisites of removed steps without repeating a link', () => {
    expect(removeStep(steps, 1).at(-1)?.requires).toEqual(['a', 'c'])
    expect(removeStep([step('a'), step('b', 'a'), step('c', 'b')], 1)[1].requires).toEqual(['a'])
    expect(links(goal, steps[1])).toEqual({ before: [steps[0]], after: [steps[3]] })
  })

  it('uses the goal step description as plain text in the first question', () => {
    expect(question(step('<b>x</b>'))).toContain('“<b>x</b>”? Find the slope')
  })

  it('respects host states and displays explicit marks without a core binding', () => {
    const host: Goal = { ...goal, reason: 'gap' }
    expect(displayGoal(host)).toBe(host)
    const web = displayGoal({ ...goal, steps: [{ ...step('a'), known: true }, step('b'), { ...step('c'), thread_id: 't' }] })
    expect(web.steps.map(s => s.state)).toEqual(['settled', 'next', 'learning'])
    expect(displayGoal({ ...goal, steps: [{ ...step('a'), known: true }] }).steps[0].state).toBe('settled')
  })
})

describe('the next review of a goal', () => {
  const skill = (pack_id: string, thread_id: string | null, due_utc: number): SkillRow =>
    ({ pack_id, task_id: 't', title: 't', thread_id, subject: 'mathematics', folder_id: null, due_utc, due: false, ready: false, firm: 2 })

  it('is the first one of its own steps', () => {
    const own: Goal = { ...goal, steps: [{ ...step('a'), thread_id: 't-1' }, { ...step('b'), thread_id: 't-2' }, step('c')] }
    expect(nextReview(own, [skill('p', null, 1), skill('p', 'elsewhere', 2), skill('p', 't-1', 9), skill('p', 't-2', 7)])).toBe(7)
    expect(nextReview(own, [])).toBeNull()
    expect(nextReview({ ...own, id: '' }, [skill('atlas.a', null, 5), skill('atlas.z', 't-1', 3)])).toBe(5)
  })
})

describe('goal graph', () => {
  it('moves along dependencies even when an unrelated topic is nearer', () => {
    const { nodes, edges } = goalLayout([step('a'), step('b'), step('c', 'b'), step('d', 'a', 'c')])
    expect(alongEdge(nodes, edges, 'a', 'down')).toBe('d')
    expect(alongEdge(nodes, edges, 'c', 'up')).toBe('b')
    expect(alongEdge(nodes, edges, 'a', 'up')).toBeNull()
  })

  it('wraps independent hand-written steps without inventing prerequisites', () => {
    const graph = goalLayout(Array.from({ length: 12 }, (_, i) => step('s' + i)))
    expect(graph.edges).toEqual([])
    expect(graph.bounds.w).toBe(996)
    expect(alongEdge(graph.nodes, graph.edges, 's0', 'down')).toBe('s3')
  })

  it('keeps twelve branching steps apart and inside the graph', () => {
    const { nodes, bounds, edges } = goalLayout([...steps, ...Array.from({ length: 8 }, (_, i) => step('s' + i, 'd'))])
    expect(edges).toHaveLength(13)
    for (const a of nodes) {
      expect(a.x).toBeGreaterThanOrEqual(0)
      expect(a.x + a.w).toBeLessThanOrEqual(bounds.w)
      for (const b of nodes) if (a.x < b.x && a.y === b.y) expect(a.x + a.w).toBeLessThanOrEqual(b.x)
    }
    expect(goalLayout([]).bounds.w).toBe(0)
    expect(goalLayout([step('a')]).bounds.h).toBe(96)
  })
})
