// Lesson tasks on the real core (review 02: UX 4, 6 and 8).
import { beforeEach, describe, expect, it } from 'vitest'
import { PortError } from '../../lib/bridge/port'
import type { WebPort } from '../../lib/bridge/webstore'
import { data, threadIdOf } from '../../lib/data/app.svelte'
import { freshData } from '../../lib/data/core.fixture'
import { lessons, sceneState, topicById } from '../../lib/demo/topics'
import { SHIFT, changeMode, confirmSolution, declineSolution, loadLesson, loadOwn, offerSolution, requestHint, retryLesson, submit } from './session'
import { lessonThread } from './state.svelte'

let port: WebPort
let n = 0
beforeEach(async () => {
  ;({ port } = await freshData())
})

describe('lesson session', () => {
  it('keeps the mode of an own topic on its thread and reads it back (UX 4)', async () => {
    const id = `u-own-${++n}`
    await data.createOwn(id, 'Atoms')
    const th = lessonThread(id, null)
    await changeMode(th, undefined, 'solo')
    expect(th.solo).toBe(true)
    expect(data.threadSummary(id)?.chat_mode).toBe('solo')
    // The default of new lessons (Settings) is another thing.
    expect(data.prefs.mode).toBe('guided')
    await changeMode(th, undefined, 'guided')
    expect(th.solo).toBe(false)
    th.mode = 'explain'
    await loadOwn(th)
    expect(th.mode).toBe('guided')
  })

  it('a lesson not started yet takes Solo from Settings; one with a conversation keeps its own mode', async () => {
    const topic = topicById('slope')!
    await data.setPrefs({ mode: 'solo' })
    const th = lessonThread(threadIdOf('slope'), topic)
    await loadLesson(th, topic)
    expect(th.mode).toBe('solo')
    expect(th.session?.view.mode).toBe('solo')
    await changeMode(th, topic, 'explain')
    expect(th.session?.view.mode).toBe('guided')
    await data.call((p) => p.messageAppend({ id: 'm-1', thread_id: th.id, kind: 'learner', body: 'hi', attachment: null, status: 'complete' }))
    await loadLesson(th, topic)
    expect(th.mode).toBe('explain')
  })

  it('two writes of one thread at the same moment keep both fields', async () => {
    const id = `u-own-${++n}`
    await data.createOwn(id, 'Atoms')
    await data.refresh(id)
    await Promise.all([data.saveThreadState(id, { draft: 'half a question' }), data.saveThreadState(id, () => ({ view: { discarded: ['r'] } }))])
    expect((await data.refresh(id)).state).toMatchObject({ draft: 'half a question', view: { discarded: ['r'] } })
  })

  it('shows a failed load and opens the task on retry (UX 6)', async () => {
    const topic = topicById('ohm')!
    const th = lessonThread(`t-ohm-retry-${++n}`, topic)
    const real = port.sessionBegin
    port.sessionBegin = async () => {
      throw new PortError({ code: 'busy', message: 'locked', retryable: true })
    }
    await loadLesson(th, topic)
    expect(th.session).toBeNull()
    expect(th.error).toMatch(/Another window or program/)
    port.sessionBegin = real
    await retryLesson(th, topic)
    expect(th.error).toBeNull()
    expect(th.session?.view.task).toBeTruthy()
  })

  it('keeps the explorer point inside the plot for every slider and shift value (UX 8)', () => {
    for (const [id, shift] of Object.entries(SHIFT)) {
      const t = topicById(id as never)!
      const y = lessons[t.id].scene.y
      for (let v = t.range.min; v <= t.range.max; v += t.range.step)
        for (let s = shift.min; s <= shift.max; s++) {
          const p = sceneState(t.id, v, s).point
          expect(p.y, `${id} at ${v}, ${s}`).toBeGreaterThanOrEqual(y.min)
          expect(p.y, `${id} at ${v}, ${s}`).toBeLessThanOrEqual(y.max)
        }
    }
  })

  it('walks the ladder to the solution: hint, offer, decline, offer, confirm; the task then takes no answer', async () => {
    const topic = topicById('sine')!
    const th = lessonThread(`t-sine-ladder-${++n}`, topic)
    await loadLesson(th, topic)
    const view = () => th.session!.view
    // Levels below the solution first, one request each; the view says what is next.
    while (view().next_hint !== 'worked_example') await requestHint(th)
    expect(view().help.length).toBeGreaterThan(0)
    expect([view().solution_offered, view().outcome]).toEqual([false, null])
    await offerSolution(th)
    expect([view().solution_offered, view().outcome, view().phase === 'done']).toEqual([true, null, false])
    await declineSolution(th)
    expect(view().solution_offered).toBe(false)
    await offerSolution(th)
    const before = view().help.length
    await confirmSolution(th)
    expect(th.error).toBeNull()
    expect([view().outcome, view().phase, view().solution_offered, view().next_hint]).toEqual(['solution_viewed', 'done', false, null])
    expect(view().help.length).toBe(before + 1)
    expect(['solution', 'answer']).toContain(view().help.at(-1)!.content.kind)
    // Nothing more is graded after the solution was shown.
    const attempts = view().attempts
    await submit(th, topic, { kind: 'numeric', value: 1 })
    expect(view().attempts).toBe(attempts)
  })

  it('says an unchanged answer was checked already without grading it again', async () => {
    const topic = topicById('slope')!
    const th = lessonThread(`t-slope-same-${++n}`, topic)
    await loadLesson(th, topic)
    const answer = { kind: 'numeric' as const, value: 999 }
    await submit(th, topic, answer)
    expect([th.unchanged, th.tried.length]).toEqual([false, 1])
    await submit(th, topic, answer)
    expect([th.unchanged, th.tried.length]).toEqual([true, 1])
    await submit(th, topic, { kind: 'numeric', value: 998 })
    expect([th.unchanged, th.tried.length]).toEqual([false, 2])
  })
})
