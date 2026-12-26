import { describe, expect, it } from 'vitest'
import { MAX_SCALE, MIN_SCALE, clampScale, fit, keepVisible, reveal, wheelFactor, zoomAt } from './viewport'

const size = { w: 800, h: 600 }

describe('zoom', () => {
  it('keeps the point under the pointer where it is', () => {
    const v = { x: 40, y: -20, k: 1 }
    const z = zoomAt(v, 1.5, 300, 200)
    // The world point under (300, 200) before and after.
    expect((300 - z.x) / z.k).toBeCloseTo((300 - v.x) / v.k)
    expect((200 - z.y) / z.k).toBeCloseTo((200 - v.y) / v.k)
    expect(z.k).toBe(1.5)
  })

  it('stays within its limits and does not drift there', () => {
    expect(clampScale(99)).toBe(MAX_SCALE)
    expect(clampScale(0)).toBe(MIN_SCALE)
    const v = { x: 10, y: 10, k: MAX_SCALE }
    expect(zoomAt(v, 2, 100, 100)).toEqual(v)
    expect(wheelFactor(-100)).toBeGreaterThan(1)
    expect(wheelFactor(100)).toBeLessThan(1)
    expect(wheelFactor(10_000)).toBe(wheelFactor(50))
  })
})

describe('fit and reveal', () => {
  it('centres content that fits, without enlarging it', () => {
    const v = fit({ x: 0, y: 0, w: 400, h: 200 }, size)
    expect(v).toEqual({ x: 200, y: 200, k: 1 })
  })

  it('shrinks wide content and starts at its beginning when even the smallest scale is too big', () => {
    expect(fit({ x: 0, y: 0, w: 1504, h: 200 }, size).k).toBeCloseTo(0.5)
    const v = fit({ x: 0, y: 0, w: 4000, h: 200 }, size, 24, 0.8)
    expect(v.k).toBe(0.8)
    expect(v.x).toBe(24)
    expect(fit({ x: 0, y: 0, w: 0, h: 0 }, size).k).toBe(1)
  })

  it('moves only as far as needed to show a node', () => {
    const v = { x: 0, y: 0, k: 1 }
    expect(reveal(v, { x: 100, y: 100, w: 200, h: 100 }, size)).toEqual(v)
    expect(reveal(v, { x: 900, y: 100, w: 200, h: 100 }, size)).toEqual({ x: -316, y: 0, k: 1 })
    expect(reveal(v, { x: -50, y: 700, w: 200, h: 100 }, size)).toEqual({ x: 66, y: -216, k: 1 })
    // A node larger than the viewport shows its start.
    expect(reveal(v, { x: 100, y: 0, w: 2000, h: 100 }, size).x).toBe(-84)
  })

  it('never lets the map be dragged out of sight', () => {
    const bounds = { x: 0, y: 0, w: 500, h: 300 }
    expect(keepVisible({ x: 5000, y: -5000, k: 1 }, bounds, size)).toEqual({ x: 736, y: -236, k: 1 })
  })
})
