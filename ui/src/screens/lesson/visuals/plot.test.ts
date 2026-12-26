import { describe, expect, it } from 'vitest'
import type { PlotPoint } from '../../../lib/bridge/chat'
import { asVisuals } from './stored'
import { nearest, niceTicks, path, segments } from './plot'

describe('niceTicks', () => {
  it('uses 1, 2, 5 steps and covers the range', () => {
    expect(niceTicks(-4, 6, 5)).toEqual([-4, -2, 0, 2, 4, 6])
    expect(niceTicks(0, 0.003, 4)).toEqual([0, 0.001, 0.002, 0.003])
    expect(niceTicks(0, 0.003, 5)).toContain(0.003)
    expect(niceTicks(0, 0.003, 5).every((v) => String(v).length <= 6)).toBe(true)
    expect(niceTicks(-1e6, 1e6, 5)).toEqual([-1e6, -5e5, 0, 5e5, 1e6])
  })

  it('has no -0 and no binary float noise', () => {
    const ticks = niceTicks(-0.3, 0.3, 5)
    expect(ticks).toContain(0)
    expect(ticks.some((v) => Object.is(v, -0))).toBe(false)
    for (const v of ticks) expect(String(v).length).toBeLessThan(6)
    expect(niceTicks(0, 0.3, 3)).toEqual([0, 0.1, 0.2, 0.3])
    expect(niceTicks(0, 1, 10).find((v) => Math.abs(v - 0.3) < 1e-12) === 0.3).toBe(true)
    for (const v of niceTicks(-0.0003, 0.0003, 4)) expect(Object.is(v, -0)).toBe(false)
  })

  it('handles degenerate and reversed bounds', () => {
    expect(niceTicks(5, 5, 4)).toEqual([5])
    expect(niceTicks(0, 0, 4)).toEqual([0])
    expect(niceTicks(6, -4, 5)).toEqual([-4, -2, 0, 2, 4, 6])
    expect(niceTicks(Number.NaN, 1, 4)).toEqual([])
  })
})

describe('segments', () => {
  it('breaks 1/x at the null and keeps one point past each edge', () => {
    const points: PlotPoint[] = [
      [-2, -0.5],
      [-1, -1],
      [-0.5, -2],
      [-0.25, -4],
      [-0.1, -10],
      [0, null],
      [0.1, 10],
      [0.25, 4],
      [0.5, 2],
      [1, 1],
      [2, 0.5],
    ]
    const runs = segments(points, [-2, 2])
    expect(runs).toHaveLength(2)
    expect(runs[0]).toEqual([
      [-2, -0.5],
      [-1, -1],
      [-0.5, -2],
      [-0.25, -4],
    ])
    expect(runs[1]).toEqual([
      [0.25, 4],
      [0.5, 2],
      [1, 1],
      [2, 0.5],
    ])
    for (const run of runs) expect(run.some(([x]) => x > 0)).toBe(run[0][0] > 0)
  })

  it('breaks tan-like data at the pole without a vertical line', () => {
    const points: PlotPoint[] = [
      [0, 0],
      [0.5, 0.55],
      [1, 1.56],
      [1.3, 3.6],
      [1.4, 5.8],
      [1.7, -7.7],
      [1.8, -4.3],
      [2, -2.19],
      [2.5, -0.75],
      [3, -0.14],
    ]
    const runs = segments(points, [-3, 3])
    expect(runs).toHaveLength(2)
    expect(runs[0].at(-1)).toEqual([1.3, 3.6])
    expect(runs[1][0]).toEqual([1.8, -4.3])
    // No consecutive pair jumps straight from above the top to below the bottom.
    for (const run of runs)
      for (let i = 1; i < run.length; i++) {
        const [a, b] = [run[i - 1][1], run[i][1]]
        expect((a > 3 && b < -3) || (a < -3 && b > 3)).toBe(false)
      }
  })

  it('keeps an isolated single point out of drawable runs', () => {
    expect(segments([[0, 1]], [-2, 2])).toEqual([])
    expect(segments([], [-2, 2])).toEqual([])
  })
})

describe('path', () => {
  it('builds a move and line path and cleans coordinates', () => {
    const d = path(
      [
        [0, 0],
        [1 / 3, 2],
      ],
      (x) => x * 10,
      (y) => y * 10,
    )
    expect(d).toBe('M0 0L3.33 20')
    expect(path([[0, 0], [1, 1]], (x) => -0 * x, (y) => y)).toBe('M0 0L0 1')
  })
})

describe('nearest', () => {
  const points: PlotPoint[] = [
    [0, 0],
    [1, 1],
    [2, null],
    [3, 2],
  ]

  it('clamps at both ends and counts null-valued points', () => {
    expect(nearest(points, -5)).toBe(0)
    expect(nearest(points, 9)).toBe(3)
    expect(nearest(points, 2.1)).toBe(2)
    expect(nearest(points, 0.4)).toBe(0)
    expect(nearest(points, 2.7)).toBe(3)
  })

  it('returns -1 for no points', () => {
    expect(nearest([], 1)).toBe(-1)
  })
})

describe('a plot restored from a file', () => {
  it('never loops on bounds that rounding cannot tell apart', () => {
    expect(niceTicks(1e17, 1e17 + 32, 5)).toEqual([])
    const plot = { kind: 'function_plot', title: 't', expr: 'x', x: [0, 1], y: [0, 1], points: [[0, 0]], table: [] }
    const kept = (over: object) => asVisuals([{ at: 0, block: { ...plot, ...over } }], '').length
    expect(kept({})).toBe(1)
    expect(kept({ y: [-1e40, 1e43] })).toBe(1)
    expect(kept({ x: [1e17, 1e17 + 32] })).toBe(0)
    expect(kept({ y: [1e17, 1e17 + 32] })).toBe(0)
    expect(kept({ y: [-1.7e308, 1.7e308] })).toBe(0)
  })
})

describe('the link of a plot', () => {
  const plot = { kind: 'function_plot', title: 't', expr: 'x', x: [0, 1], y: [0, 1], points: [[0, 0]], table: [] }
  const block = (link: unknown) => asVisuals([{ at: 0, block: { ...plot, link } }], '')[0]?.block

  it('keeps 1, 2 and 3', () => {
    for (const link of [1, 2, 3]) expect(block(link)).toMatchObject({ link })
  })

  it('drops anything else and keeps the plot', () => {
    for (const link of [undefined, null, 0, 4, '1', 1.5, [1], { a: 1 }]) {
      expect(block(link)).toMatchObject({ kind: 'function_plot' })
      expect(block(link)).not.toHaveProperty('link')
    }
  })
})
