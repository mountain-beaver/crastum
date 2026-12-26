import { beforeEach, describe, expect, it } from 'vitest'
import { freshData, solveTopic } from '../../lib/data/core.fixture'
import type { WebPort } from '../../lib/bridge/webstore'
import { buildsOn, forecast, nextStep, pastAnswers, topicMaps } from './overview.svelte'
import { budget, planStore } from './plan.svelte'

let port: WebPort
beforeEach(async () => {
  ;({ port } = await freshData())
  topicMaps.reset()
})

const ROBOTICS = ['slope', 'parabola', 'sine', 'harmonic'] as const

describe('forecast', () => {
  it('fills the study time of each week with the topics in order', () => {
    // 4 days of 30 minutes leave 102 minutes of study a week; four topics of 60 need 240.
    const f = forecast(ROBOTICS, budget(4, 30), () => 0)
    expect(f.weeks).toBe(3)
    expect(f.stops.map((s) => [s.from, s.to])).toEqual([[1, 1], [1, 2], [2, 2], [2, 3]])
  })

  it('counts only what is left and follows the pace', () => {
    const half = (t: string) => (t === 'slope' ? 1 : t === 'parabola' ? 0.5 : 0)
    const f = forecast(ROBOTICS, budget(4, 30), half)
    expect(f.stops[0]).toEqual({ topic: 'slope', done: true, from: null, to: null })
    expect(f.weeks).toBe(2)
    expect(forecast(ROBOTICS, budget(7, 60), half).weeks).toBe(1)
    expect(forecast(ROBOTICS, budget(4, 30), () => 1).weeks).toBe(0)
    expect(forecast([], budget(4, 30)).weeks).toBe(0)
  })
})

describe('next step and past answers', () => {
  it('names the first unsolved task of the current topic, and it is on that topic\u2019s map', async () => {
    await planStore.apply({ goal: 'Math for robotics', track: 'Math for robotics', topics: [], days: 4, minutes: 30 })
    expect(nextStep()?.topic).toBe('slope')
    await solveTopic(port, 'slope')
    await solveTopic(port, 'parabola', 2)
    const step = nextStep()!
    expect(step.topic).toBe('parabola')
    await topicMaps.load()
    expect(topicMaps.error).toBeNull()
    expect(Object.keys(topicMaps.maps)).toHaveLength(7)
    const map = topicMaps.maps.parabola
    expect(map.nodes.find((n) => n.id === step.task)).toMatchObject({ category: 'unknown' })
    const linked = map.links[0]
    expect(buildsOn(map, linked.to).map((n) => n.id)).toContain(linked.from)
  })

  it('lists the past answers of one task with their dates', async () => {
    await solveTopic(port, 'slope', 1)
    await topicMaps.load()
    const done = topicMaps.maps.slope.nodes.filter((n) => n.evidence > 0)
    expect(done).toHaveLength(1)
    const past = pastAnswers('slope', done[0].id)
    expect(past).toHaveLength(1)
    expect(past[0]).toMatchObject({ correct: true, repair: null })
    expect(past[0].at).toBeGreaterThan(0)
    expect(pastAnswers('slope', 'no-such-task')).toEqual([])
  })
})
