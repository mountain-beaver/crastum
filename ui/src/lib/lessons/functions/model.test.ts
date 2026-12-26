import { describe, expect, it, vi } from 'vitest'
import { answers, back, undoes } from './math'
import { FunctionModel } from './model.svelte'

// Nothing here waits for a frame: the state is set before the picture moves.
vi.stubGlobal('requestAnimationFrame', () => 1)
vi.stubGlobal('cancelAnimationFrame', () => undefined)

describe('functions', () => {
  it('answers as the texts say: two answers on the circle until the cut reaches the middle', () => {
    expect(answers(1.5, -3)).toHaveLength(2)
    expect(answers(3, -3)).toEqual([0])
    for (let x = -3; x <= 3; x += 0.1) expect(answers(x, 0).length).toBeLessThanOrEqual(1)
    expect(undoes(['minus', 'halve'])).toBe(true)
    expect(undoes(['halve', 'minus'])).toBe(false)
    expect(back(['minus', 'halve'], 5)).toBe(2)
  })

  it('reports the goals', () => {
    const m = new FunctionModel()
    m.show('record')
    m.feed(-1)
    m.keep()
    m.feed(1)
    expect(m.done).toBe(false)
    m.keep()
    expect(m.done).toBe(true)
    m.show('shift')
    m.change(-2, -2)
    expect(m.done).toBe(false)
    m.change(2, -2)
    expect(m.done).toBe(true)
    m.show('single')
    m.trim(1)
    m.settle()
    expect(m.done).toBe(false)
    m.trim(0.1)
    m.settle()
    expect([m.cut, m.done]).toEqual([0, true])
    m.show('undo')
    m.press('halve')
    m.press('minus')
    expect(m.done).toBe(false)
    m.press('minus')
    m.press('halve')
    expect(m.done).toBe(true)
  })

  it('reaches the two inputs and the cut by arrow steps', () => {
    const m = new FunctionModel()
    m.show('record')
    for (let i = 0; i < 14; i++) m.feed(m.x + 0.1)
    expect(m.x).toBe(-1)
    m.keep()
    for (let i = 0; i < 20; i++) m.feed(m.x + 0.1)
    m.keep()
    expect(m.done).toBe(true)
    m.show('single')
    for (let i = 0; i < 6; i++) m.trim(m.cut + 0.5)
    m.settle()
    expect(m.done).toBe(true)
  })
})
