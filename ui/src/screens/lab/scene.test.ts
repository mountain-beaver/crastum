import { describe, expect, it } from 'vitest'
import { DEFAULT_VIEW, PITCH_MAX, PITCH_MIN, clampPitch, drawScene, sceneScale, type Palette } from './scene'

const palette: Palette = { plot: 'p', projection: 'q', text: 't', muted: 'm', ground: 'g', font: 'sans-serif' }

function fakeContext() {
  const calls: string[] = []
  const handler: ProxyHandler<object> = {
    get: (_t, prop: string) => (prop === 'measureText' ? () => ({ width: 40 }) : () => void calls.push(prop)),
    set: () => true,
  }
  return { ctx: new Proxy({}, handler) as unknown as CanvasRenderingContext2D, calls }
}

describe('scene', () => {
  it('clamps the elevation', () => {
    expect(clampPitch(-1)).toBe(PITCH_MIN)
    expect(clampPitch(9)).toBe(PITCH_MAX)
    expect(clampPitch(0.5)).toBe(0.5)
  })

  it('scale fits the largest solid and shrinks with the stage', () => {
    expect(sceneScale(630, 320)).toBeGreaterThan(sceneScale(360, 230))
    expect(sceneScale(10, 10)).toBeGreaterThanOrEqual(4)
  })

  it('draws the faces, rings and slice of both solids and skips a collapsed stage', () => {
    for (const solid of ['cylinder', 'cone'] as const) {
      const { ctx, calls } = fakeContext()
      drawScene(ctx, 400, 300, { solid, radius: 3, height: 6, slice: 50 }, DEFAULT_VIEW, palette)
      expect(calls.filter((c) => c === 'fill').length).toBeGreaterThan(70)
      expect(calls).toContain('fillText')
    }
    const { ctx, calls } = fakeContext()
    drawScene(ctx, 10, 10, { solid: 'cone', radius: 3, height: 6, slice: 100 }, DEFAULT_VIEW, palette)
    expect(calls).toEqual(['clearRect'])
  })
})
