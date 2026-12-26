import { describe, expect, it, vi } from 'vitest'
import { direction, stretchOf, towards, REPEATED } from './math'
import { EigenModel } from './model.svelte'

// Nothing here waits for a frame: the state is set before the picture moves.
vi.stubGlobal('requestAnimationFrame', () => 1)
vi.stubGlobal('cancelAnimationFrame', () => undefined)

describe('eigenvectors', () => {
  it('turns almost every direction to the strong line and leaves the other line alone', () => {
    expect(direction(15, 6)[0]).toBeCloseTo(Math.SQRT1_2, 2)
    expect(stretchOf(REPEATED, towards(135))).toBeCloseTo(1, 9)
    expect(direction(135, 6)[1]).toBeCloseTo(Math.SQRT1_2, 9)
    expect(stretchOf(REPEATED, towards(100))).toBeNull()
  })

  it('reports the goals', () => {
    const m = new EigenModel()
    m.show('find')
    m.search(45)
    m.search(225)
    expect(m.done).toBe(false)
    m.search(270)
    expect([m.stretched! > 1.99 && m.stretched! < 2.01, m.done]).toEqual([true, true])
    m.show('compute')
    m.tryNumber(1)
    expect([m.determinant, m.done]).toEqual([0, false])
    m.tryNumber(3)
    expect(m.done).toBe(true)
    m.show('repeat')
    for (let i = 0; i < 4; i++) m.again()
    expect(m.done).toBe(false)
    m.begin(315)
    for (let i = 0; i < 3; i++) m.again()
    expect(m.off).toBeCloseTo(90, 6)
    expect(m.done).toBe(true)
    m.show('turn')
    m.rotate(360)
    expect(m.done).toBe(false)
    m.rotate(180)
    expect(m.done).toBe(true)
  })
})
