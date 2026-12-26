import { describe, expect, it, vi } from 'vitest'
import { absolute, ANSWERS, mean, median, squared } from './math'
import { LossModel } from './model.svelte'

// Nothing here waits for a frame: the state is set before the picture moves.
vi.stubGlobal('requestAnimationFrame', () => 1)
vi.stubGlobal('cancelAnimationFrame', () => undefined)

describe('the loss function', () => {
  it('has its bottoms where the text says: squares at the mean, lengths at the median', () => {
    const best = (loss: (a: readonly number[], p: number) => number) => Array.from({ length: 40 }, (_, p) => p).reduce((a, b) => (loss(ANSWERS, b) < loss(ANSWERS, a) ? b : a))
    expect([best(squared), mean(ANSWERS)]).toEqual([15, 15])
    expect([best(absolute), median(ANSWERS)]).toEqual([12, 12])
    expect([absolute(ANSWERS, 12), absolute(ANSWERS, 15), squared(ANSWERS, 12), squared(ANSWERS, 15)]).toEqual([23, 26, 251, 206])
    expect([squared(ANSWERS, 9), squared(ANSWERS, 21)]).toEqual([386, 386])
  })

  it('reaches every goal with the arrow keys', () => {
    const m = new LossModel()
    m.show('square')
    m.move(15)
    expect(m.done).toBe(false)
    m.move(22)
    for (let i = 0; i < 7; i++) m.nudge(-1)
    expect(m.done).toBe(true)
    m.show('length')
    for (let i = 0; i < 9; i++) m.nudge(-1)
    expect(m.done).toBe(false)
    m.nudge(-1)
    expect(m.done).toBe(true)
    m.show('wild')
    for (let i = 0; i < 5; i++) m.moveFar(m.far + 1)
    expect(m.done).toBe(false)
    m.moveFar(m.far + 1)
    expect([m.done, m.median]).toEqual([true, 12])
    m.show('knob')
    for (let i = 0; i < 12; i++) m.nudge(1)
    expect([m.p, m.done, m.seen]).toEqual([21, true, [9, 21]])
  })
})
