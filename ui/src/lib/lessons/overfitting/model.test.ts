import { describe, expect, it, vi } from 'vitest'
import { BEST, DEGREES, ENOUGH, FIVE, fitPolynomial, KNOWN, leastSquares, missOf, NEW, PEEKED, TOP, typicalMiss } from './math'
import { CurveModel } from './model.svelte'

// Nothing here waits for a frame: the state is set before the picture moves.
vi.stubGlobal('requestAnimationFrame', () => 1)
vi.stubGlobal('cancelAnimationFrame', () => undefined)

describe('overfitting', () => {
  it('fits by least squares without losing accuracy at the highest degree', () => {
    expect(leastSquares([[1, 0], [1, 1], [1, 2]], [1, 3, 5])).toEqual([expect.closeTo(1, 9), expect.closeTo(2, 9)])
    const cubic = (x: number) => 2 - x / 10 + (x / 20) ** 3
    const points = KNOWN.slice(0, 10).map(([x]) => [x, cubic(x)] as const)
    expect(typicalMiss(fitPolynomial(points, TOP), points)).toBeLessThan(1e-8)
    expect(fitPolynomial(points, TOP)(30)).toBeCloseTo(cubic(30), 6)
  })

  it('has the numbers the texts give', () => {
    const fixed = (v: number) => Number(v.toFixed(2))
    const train = DEGREES.map((d) => missOf(d, KNOWN.slice(0, 10)))
    train.slice(1).forEach((miss, i) => expect(miss).toBeLessThan(train[i]))
    expect(fixed(train[TOP - 1])).toBe(0)
    expect([BEST, PEEKED, ENOUGH]).toEqual([3, 6, 40])
    expect([fixed(missOf(1, NEW)), fixed(missOf(3, NEW)), fixed(missOf(9, NEW))]).toEqual([1.62, 0.52, 2.84])
    expect(DEGREES.filter((d) => missOf(d, NEW) > missOf(1, NEW))).toEqual([9])
    for (const d of DEGREES.filter((d) => d > 3)) expect(missOf(d, NEW)).toBeGreaterThan(missOf(3, NEW))
    expect([fixed(missOf(9, NEW, 30)), fixed(missOf(9, NEW, 40))]).toEqual([0.55, 0.5])
    expect([fixed(missOf(6, FIVE)), fixed(missOf(6, NEW))]).toEqual([0.41, 0.69])
  })

  it('reaches every goal one degree at a time', () => {
    const m = new CurveModel()
    const walk = (to: number) => {
      while (m.degree !== to) {
        m.setDegree(m.degree + Math.sign(to - m.degree))
        m.rest()
      }
    }
    m.show('bend')
    walk(8)
    expect(m.done).toBe(false)
    walk(9)
    expect(m.done).toBe(true)
    m.show('new')
    walk(9)
    expect(m.done).toBe(false)
    m.toggleNew()
    expect(m.done).toBe(true)
    m.show('curves')
    walk(3)
    expect(m.done).toBe(false)
    walk(9)
    walk(3)
    expect(m.done).toBe(true)
    m.show('more')
    m.setCount(80)
    m.rest()
    expect(m.done).toBe(false)
    m.setCount(40)
    m.rest()
    expect(m.done).toBe(true)
    m.show('peek')
    walk(5)
    expect(m.done).toBe(false)
    walk(FIVE.length + 1)
    expect(m.done).toBe(true)
  })
})
