// The tasks of a lesson on the real core: a miss keeps the answer and says why, help is recorded,
// and what was done is there again when the page opens anew.
import { beforeEach, describe, expect, it } from 'vitest'
import { data, threadIdOf } from '../../lib/data/app.svelte'
import { freshData } from '../../lib/data/core.fixture'
import { CourseTasks } from './tasks.svelte'

const IDS = ['one-step', 'step-size', 'one-jump', 'two-knobs', 'stuck', 'plateau']
const page = () => new CourseTasks('gradient-descent', IDS)

describe('the tasks of a lesson', () => {
  beforeEach(async () => void (await freshData()))

  it('start nothing until the learner does something', () => {
    const tasks = page()
    expect([tasks.finished, tasks.missed.length]).toEqual([0, 0])
    expect(data.threadSummary(threadIdOf('gradient-descent'))).toBeUndefined()
  })

  it('keep a wrong answer in the field, explain it and count the miss', async () => {
    const task = page().byId('one-step')
    task.draft.text = '1.7'
    await task.submit()
    expect(task.receipt?.correct).toBe(false)
    expect(task.repair?.tag).toBe('uphill')
    expect(task.wrongLine).toBe(task.repair?.repair)
    expect([task.draft.text, task.finished, task.missed]).toEqual(['1.7', false, true])
    await task.submit()
    expect([task.unchanged, task.attempts]).toEqual([true, 1])
    task.draft.text = '2.3'
    await task.submit()
    expect([task.finished, task.solved, task.missed]).toEqual([true, true, true])
  })

  it('say what is wrong with an empty answer and send nothing', async () => {
    const task = page().byId('step-size')
    await task.submit()
    expect(task.error?.()).toBeTruthy()
    expect(task.session).toBeNull()
  })

  it('show the hint, then the solution, and finish with it', async () => {
    const task = page().byId('two-knobs')
    await task.hint()
    expect(task.session?.view.help).toHaveLength(1)
    await task.offer()
    expect(task.session?.view.solution_offered).toBe(true)
    await task.confirm()
    expect([task.finished, task.solved, task.missed]).toEqual([true, false, true])
  })

  it('are as they were when the page opens again', async () => {
    const before = page()
    before.byId('one-jump').draft.text = '0.2'
    await before.byId('one-jump').submit()
    before.byId('stuck').draft.key = 'small'
    await before.byId('stuck').submit()
    const again = page()
    await again.restore()
    expect(again.finished).toBe(1)
    expect(again.byId('stuck').repair?.tag).toBe('small')
    expect(again.missed.map((x) => x.id)).toEqual(['stuck'])
  })
})
