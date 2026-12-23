// The practice store on the real core: assessment runs, answers and results through the web port.
import { beforeEach, describe, expect, it } from 'vitest'
import type { WebPort } from '../../lib/bridge/webstore'
import { data } from '../../lib/data/app.svelte'
import { freshData, packTasks, rightDraft, sceneSetting, wrongDraft, type PackTask } from '../../lib/data/core.fixture'
import { PortError } from '../../lib/bridge/port'
import { toast } from '../../lib/ui'
import { planStore } from '../plan/plan.svelte'
import { passedTopics, practice } from './practice.svelte'

const until = async (f: () => boolean, what: string) => {
  for (let i = 0; i < 200 && !f(); i++) await new Promise((r) => setTimeout(r, 5))
  if (!f()) throw new Error(`timed out waiting for ${what}`)
}

/** The attempt now (a call, so TypeScript does not keep a narrowing across awaits). */
const current = () => practice.attempt

/** The pack task the current exam item shows. */
function itemTask(topic: string): PackTask {
  const prompt = practice.attempt!.status.current!.prompt
  return packTasks(topic).find((t) => t.prompt === prompt)!
}

/** Answers the current item right (or with an unrelated wrong value) through the store. */
async function answer(topic: string, right = true) {
  const a = practice.attempt!
  const task = itemTask(topic)
  if (task.answer.kind === 'scene') {
    const s = sceneSetting(topic, task.answer.goal as number[])
    a.scene.value = right ? s.value : a.scene.value === 0 ? 1 : 0
    a.scene.shift = s.shift
  } else {
    a.draft = right ? rightDraft(task) : wrongDraft(task)
  }
  await practice.answer()
}

let port: WebPort
beforeEach(async () => {
  ;({ port } = await freshData())
  practice.attempt = null
  practice.pending = null
  practice.view = 'overview'
})

describe('practice attempt', () => {
  it('runs from start to a scored result graded by the core and keeps the result', async () => {
    // The starting plan's current week is slope.
    expect(practice.request({ kind: 'placement' })).toBe(true)
    await until(() => practice.attempt !== null, 'the run')
    expect(practice.view).toBe('exam')
    const total = practice.attempt!.status.total
    expect(total).toBe(packTasks('slope').length)
    for (let i = 0; i < total; i++) await answer('slope', i !== 1)
    expect(practice.attempt).toBeNull()
    expect(practice.view).toBe('recap')
    const result = practice.recap!
    expect(result.result.score).toBe(total - 1)
    expect(result.result.items.filter((x) => !x.correct)).toHaveLength(1)
    // 4 of 5 passes a placement check (80 %); other kinds never reorder the plan.
    expect(passedTopics(result)).toEqual(['slope'])
    expect(passedTopics({ ...result, kind: 'quick' })).toEqual([])
    expect(practice.announcement).toMatch(new RegExp(` finished: ${total - 1} of ${total} correct\\.$`))
    expect(practice.results[0].id).toBe(result.id)
    // Kept: a restart finds the finished run's result again.
    expect((await port.threadOpen({ thread_id: 't-slope' })).runs.some((r) => r.run_id === result.id && r.finished)).toBe(true)
    await data.reload()
    expect(data.results.map((r) => r.run.run_id)).toContain(result.id)
  })

  it('pauses on exit, asks before replacing, resumes and discards on request', async () => {
    practice.request({ kind: 'exam' })
    await until(() => practice.attempt !== null, 'the run')
    await answer('slope')
    practice.exit()
    expect(practice.view).toBe('overview')
    expect(practice.attempt?.status.cursor).toBe(1)
    expect(practice.request({ kind: 'quick' })).toBe(true)
    expect(practice.pending).toEqual({ kind: 'quick' })
    expect(practice.attempt?.kind).toBe('exam')
    practice.cancelPending()
    await practice.resume()
    expect(practice.view).toBe('exam')
    practice.exit()
    practice.request({ kind: 'review', topic: 'ohm' })
    await practice.confirmPending()
    expect(practice.attempt?.kind).toBe('review')
    expect(practice.attempt?.topic).toBe('ohm')
    await practice.discard()
    expect(practice.attempt).toBeNull()
    expect(practice.view).toBe('overview')
    // The discarded runs are not offered again after a restart.
    await data.reload()
    practice.sync()
    expect(practice.attempt).toBeNull()
  })

  it('resumes an open exam after a restart at the item it stopped on', async () => {
    const { storage } = await freshData()
    practice.request({ kind: 'exam' })
    await until(() => practice.attempt !== null, 'the run')
    await answer('slope')
    await answer('slope')
    const run = practice.attempt!.runId
    practice.attempt = null
    await freshData(storage)
    practice.sync()
    const resumed = current()
    expect(resumed?.runId).toBe(run)
    expect(resumed?.status.cursor).toBe(2)
  })

  it('never sends an answer twice: a second call while one is on its way does nothing', async () => {
    practice.request({ kind: 'quick' })
    await until(() => practice.attempt !== null, 'the run')
    const task = itemTask('slope')
    const a = practice.attempt!
    if (task.answer.kind === 'scene') {
      const s = sceneSetting('slope', task.answer.goal as number[])
      a.scene.value = s.value
      a.scene.shift = s.shift
    } else a.draft = rightDraft(task)
    await Promise.all([practice.answer(), practice.answer()])
    expect(practice.attempt!.status.cursor).toBe(1)
  })

  it('starts nothing on a plan without topics and keeps the paused attempt (review finding 1)', async () => {
    const start = { ...planStore.settings }
    practice.request({ kind: 'exam' })
    await until(() => practice.attempt !== null, 'the run')
    await answer('slope')
    practice.exit()
    await planStore.apply({ ...start, goal: 'Pass calculus I', track: '', topics: [] })
    expect(practice.request({ kind: 'quick' })).toBe(false)
    // The reason stays until dismissed (an alert, no timer).
    expect(toast.alert?.text).toMatch(/no topics yet/)
    toast.dismiss(toast.alert!.id)
    expect(practice.pending).toBeNull()
    expect(practice.attempt?.kind).toBe('exam')
    expect(practice.attempt?.status.cursor).toBe(1)
    // A start that names its topic still works without a plan.
    expect(practice.request({ kind: 'review', topic: 'ohm' })).toBe(true)
    expect(practice.pending).toEqual({ kind: 'review', topic: 'ohm' })
    practice.cancelPending()
  })

  it('keeps a run whose scoring failed on screen and scores it on retry (review 02, UX 3)', async () => {
    practice.request({ kind: 'review', topic: 'ohm' })
    await until(() => practice.attempt !== null, 'the run')
    const total = practice.attempt!.status.total
    const real = port.runFinish
    port.runFinish = async () => {
      throw new PortError({ code: 'write_failed', message: 'the write failed', retryable: true, detail: null })
    }
    for (let i = 0; i < total; i++) await answer('ohm')
    const a = current()!
    expect(a.status.current).toBeNull()
    expect(a.error).toMatch(/Saving failed/)
    expect(practice.view).toBe('exam')
    // Exit and Resume: the run is still offered and finishing is tried again.
    practice.exit()
    await practice.resume()
    expect(current()?.error).toMatch(/Saving failed/)
    port.runFinish = real
    await practice.finish()
    expect(practice.attempt).toBeNull()
    expect(practice.view).toBe('recap')
    expect(practice.recap!.result.total).toBe(total)
  })

  it('offers runs again when the stored view of a thread has an unexpected shape (review 02, correctness 10)', async () => {
    practice.request({ kind: 'exam' })
    await until(() => practice.attempt !== null, 'the run')
    await answer('slope')
    const run = practice.attempt!.runId
    await data.saveThreadState('t-slope', { view: { discarded: 5 } as never })
    await data.reload()
    practice.attempt = null
    expect(() => practice.sync()).not.toThrow()
    expect(current()?.runId).toBe(run)
    expect(data.viewOf('t-slope')).toEqual({ discarded: undefined })
  })

  it('stamps results with the core’s finish time (review finding 6)', async () => {
    const before = Date.now()
    practice.request({ kind: 'review', topic: 'ohm' })
    await until(() => practice.attempt !== null, 'the run')
    const total = practice.attempt!.status.total
    for (let i = 0; i < total; i++) await answer('ohm')
    expect(practice.recap!.at).toBeGreaterThanOrEqual(before)
    expect(practice.recap!.at).toBeLessThanOrEqual(Date.now())
  })
})
