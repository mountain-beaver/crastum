import { describe, expect, it } from 'vitest'
import { fmt, sliceArea, sliceHeight, sliceRadius, tableRows, volume, type Dims } from './model'

const cylinder: Dims = { solid: 'cylinder', radius: 3, height: 6, slice: 50 }
const cone: Dims = { ...cylinder, solid: 'cone' }

describe('solids model', () => {
  it('volume: π r² h and π r² h / 3', () => {
    expect(volume(cylinder)).toBeCloseTo(Math.PI * 54, 10)
    expect(volume(cone)).toBeCloseTo(Math.PI * 18, 10)
    expect(volume(cone) * 3).toBeCloseTo(volume(cylinder), 10)
  })

  it('slice radius: r for a cylinder, r (1 − q) for a cone', () => {
    expect(sliceRadius(cylinder)).toBe(3)
    expect(sliceRadius(cone)).toBe(1.5)
    expect(sliceRadius(cone, 0)).toBe(3)
    expect(sliceRadius(cone, 100)).toBe(0)
  })

  it('slice area π ρ² and slice height', () => {
    expect(sliceArea(cylinder)).toBeCloseTo(Math.PI * 9, 10)
    expect(sliceArea(cone)).toBeCloseTo(Math.PI * 2.25, 10)
    expect(sliceHeight(cone, 25)).toBe(1.5)
  })

  it('table rows are ascending, unique and contain the current slice', () => {
    const { rows, current } = tableRows({ ...cone, slice: 40 }, [0, 25, 50, 75, 100])
    expect(rows.map((r) => r.slice)).toEqual([0, 25, 40, 50, 75, 100])
    expect(current).toBe(2)
    expect(rows[2].radius).toBeCloseTo(1.8, 10)
    const again = tableRows(cone, [0, 25, 50, 75, 100])
    expect(again.rows).toHaveLength(5)
    expect(again.current).toBe(2)
  })

  it('formats without grouping or negative zero', () => {
    expect(fmt(169.646)).toBe('169.65')
    expect(fmt(3)).toBe('3')
    expect(fmt(1.5)).toBe('1.5')
    expect(fmt(0.0001)).toBe('0')
    expect(fmt(1234.5)).toBe('1234.5')
  })
})
