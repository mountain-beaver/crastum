import { describe, expect, it, vi } from 'vitest'
import { AREA_RATE, after, areaAt, GROWTH, SIDE, TICK } from './math'
import { ChainModel } from './model.svelte'

// Nothing here waits for a frame: the state is set before the picture moves.
vi.stubGlobal('requestAnimationFrame', () => 1)
vi.stubGlobal('cancelAnimationFrame', () => undefined)

describe('the chain rule', () => {
  it('agrees with the numbers of the texts', () => {
    expect(AREA_RATE).toBe(20)
    // A quarter of a second: two strips of 5 by 0.5 and a corner of 0.25.
    expect(areaAt(TICK) - areaAt(0)).toBeCloseTo(2 * SIDE * GROWTH * TICK + (GROWTH * TICK) ** 2, 9)
    const m = new ChainModel()
    m.show('place')
    m.move(1)
    expect([m.u, m.outerFactor]).toEqual([4, 8])
    expect(m.dy).toBeCloseTo(2.49, 9)
    expect(after(0.8)).toBeCloseTo(0.107, 3)
  })

  it('reports the goals', () => {
    const m = new ChainModel()
    expect(m.guess('ten')).toMatchObject({ reply: 'ten' })
    m.show('rates')
    m.factor('a', 1)
    m.factor('b', 1)
    // Both links at 1 give the rate 1 without any multiplying.
    expect([m.rate, m.done]).toEqual([1, false])
    m.factor('a', 2)
    m.factor('b', 0)
    expect([m.rate, m.done]).toEqual([1, true])
    m.show('place')
    m.move(0.9)
    expect(m.done).toBe(false)
    m.move(1)
    // Passing over the place is not finding it.
    expect(m.done).toBe(false)
    m.settle()
    expect(m.done).toBe(true)
    m.show('longer')
    m.cycle(0)
    expect(m.done).toBe(false)
    // 3 -> -2, 1.5 -> 0.5 (over 2, 3, -2), 1.5 -> 3
    m.cycle(0)
    for (let i = 0; i < 4; i++) m.cycle(1)
    for (let i = 0; i < 2; i++) m.cycle(2)
    expect(m.links).toEqual([-2, 0.5, 3])
    expect([m.total, m.done]).toEqual([-3, true])
    m.show('layers')
    m.weigh(0.9)
    m.settle()
    expect(m.found).toEqual([false, false])
    m.weigh(0.8)
    m.settle()
    expect([m.found, m.done]).toEqual([[true, false], false])
    m.weigh(1.26)
    m.settle()
    expect(m.done).toBe(true)
  })

  it('keeps every handle inside its ends', () => {
    const m = new ChainModel()
    m.show('rates')
    m.step(9)
    expect(m.dx).toBe(0.4)
    m.factor('a', 99)
    m.factor('b', 99)
    // The longest step still fits the line: 0.4 * 9.
    expect(m.dx * m.rate).toBeLessThanOrEqual(4.4)
    m.show('place')
    m.move(-1)
    expect(m.x).toBe(0)
    m.move(5)
    expect(m.x).toBe(2)
    m.show('layers')
    m.weigh(3)
    expect(m.w).toBe(1.5)
  })
})
