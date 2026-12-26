// A slip the plan calls always opens something to do (on the real core).
import { readFileSync } from 'node:fs'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { WebPort } from '../../lib/bridge/webstore'
import { buildAnswer } from '../../lib/data/answer'
import { data, sessionIdOf, threadIdOf } from '../../lib/data/app.svelte'
import { freshData, wrongDraft, type PackTask } from '../../lib/data/core.fixture'
import { places } from '../../lib/data/places.svelte'
import { review } from '../practice/review.svelte'
import { exampleGoal } from './goals'
import { planStore } from './plan.svelte'
import { openSlip } from './step'

const HOUR = 3_600_000
const BASE = new Date(2026, 11, 16, 9, 0, 0).getTime()

let port: WebPort
let event = 0
beforeEach(async () => {
  vi.useFakeTimers({ toFake: ['Date'] })
  vi.setSystemTime(BASE)
  ;({ port } = await freshData())
  review.reset()
})
afterEach(() => vi.useRealTimers())

/** Gets a task of `topic` wrong once, in its lesson: the first one, or the one at `nth`. */
async function miss(topic: string, path: string, nth = 0) {
  const task = (JSON.parse(readFileSync(new URL(`../../../../packs/${path}.json`, import.meta.url), 'utf8')) as { tasks: PackTask[] }).tasks[nth]
  const pack = (await port.packList()).find((p) => p.id === `atlas.${topic}`)!
  const thread = threadIdOf(topic)
  await port.threadCreate({ id: thread, subject: 'math', title: pack.title, kind: 'lesson', topic })
  const session = sessionIdOf(topic, task.id, 'guided')
  const opened = await port.sessionBegin({ thread_id: thread, session_id: session, pack_id: pack.id, pack_rev: pack.rev, task_id: task.id, mode: 'guided' })
  const built = buildAnswer(opened.view.input, wrongDraft(task))
  if (!built.ok) throw new Error(built.error)
  vi.setSystemTime(Date.now() + 1000)
  await port.attemptSubmit({ session_id: session, client_event: `e-slip-${++event}`, answer: built.answer })
  vi.setSystemTime(Date.now() + 1000)
  await data.reload()
  await places.refresh(port.places)
  return task.id
}

const reason = () => exampleGoal([], places.skills).reason

describe('a slip', () => {
  it('waits for tomorrow, then opens the missed task of a lesson in another variant', async () => {
    const task = await miss('functions', 'lessons/functions')
    expect(places.skills).toMatchObject([{ task_id: task, firm: 1, ready: false, redo: false }])
    expect(reason()).not.toBe('gap')
    vi.setSystemTime(BASE + 25 * HOUR)
    await data.reload()
    await places.refresh(port.places)
    expect(places.skills).toMatchObject([{ task_id: task, firm: 1, redo: true }])
    expect(reason()).toBe('gap')
    openSlip('functions')
    await review.load()
    expect(review.queue!.items.map((i) => [i.task, i.variant])).toEqual([[task, 1]])
  })

  it('is asked for once: leaving Review without an answer brings the whole queue back', async () => {
    const task = await miss('functions', 'lessons/functions')
    await miss('functions', 'lessons/functions', 1)
    vi.setSystemTime(BASE + 25 * HOUR)
    await data.reload()
    await places.refresh(port.places)
    openSlip('functions')
    await review.load()
    expect(review.queue!.items).toHaveLength(1)
    review.leave()
    await review.load()
    expect(review.queue!.items.map((i) => i.task)).toContain(task)
    expect(review.queue!.items).toHaveLength(2)
  })

  it('is not called for a task without variants missed today', async () => {
    await planStore.apply({ goal: 'Math for robotics', track: 'Math for robotics', topics: [], days: 4, minutes: 30 })
    await miss('sine', 'sine', 1)
    expect(places.skills).toMatchObject([{ firm: 1, redo: false }])
    expect(reason()).not.toBe('gap')
  })

  it('opens the review of a task without variants once it is due', async () => {
    await planStore.apply({ goal: 'Math for robotics', track: 'Math for robotics', topics: [], days: 4, minutes: 30 })
    const task = await miss('sine', 'sine', 1)
    vi.setSystemTime(BASE + 25 * HOUR)
    await data.reload()
    await places.refresh(port.places)
    expect(places.skills).toMatchObject([{ redo: true }])
    openSlip('sine')
    await review.load()
    expect(review.queue!.items.map((i) => i.task)).toEqual([task])
  })
})
