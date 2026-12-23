import { describe, expect, it } from 'vitest'
import { content } from '../../lib/bridge/content'
import { drawScene, valueLabelY, type Palette } from './draw'

const palette: Palette = { plot: 'a', projection: 'b', grid: 'c', axis: 'd', label: 'e', ground: 'f', font: 'sans-serif' }

/** A canvas context that records the text it is asked to draw and ignores everything else. */
function recorder() {
  const texts: { s: string; x: number; y: number }[] = []
  const g = new Proxy(
    {},
    {
      get: (_t, prop) => (prop === 'fillText' ? (s: string, x: number, y: number) => texts.push({ s, x, y }) : () => {}),
      set: () => true,
    },
  )
  return { g: g as unknown as CanvasRenderingContext2D, texts }
}

/** Counts dashed strokes and the clip rectangles of one drawing. */
function dashes(trace: boolean, angle: number) {
  const dash: number[][] = []
  const clips: number[][] = []
  let pending: number[] | null = null
  let saves = 0
  let restores = 0
  const g = new Proxy(
    {},
    {
      get: (_t, prop) =>
        prop === 'save'
          ? () => saves++
          : prop === 'restore'
            ? () => restores++
            : prop === 'setLineDash'
          ? (d: number[]) => d.length && dash.push(d)
          : prop === 'rect'
            ? (...r: number[]) => (pending = r)
            : prop === 'clip'
              ? () => pending && clips.push(pending)
              : () => {},
      set: () => true,
    },
  )
  const spec = content.lesson('sine').scene
  const state = content.sceneState('sine', angle)
  drawScene(g as unknown as CanvasRenderingContext2D, 900, 360, spec, state, state, palette, true, trace)
  return { dash, clips, saves, restores }
}

function draw(angle: number, w: number, h: number) {
  const { g, texts } = recorder()
  const spec = content.lesson('sine').scene
  const state = content.sceneState('sine', angle)
  drawScene(g, w, h, spec, state, state, palette, true)
  return texts
}

describe('sine scene labels', () => {
  it('moves the value label off the degree labels at 270 degrees', () => {
    for (const [w, h] of [
      [900, 360],
      [353, 300],
    ]) {
      const texts = draw(270, w, h)
      const tick = texts.find((t) => t.s === '270°')
      expect(tick, `${w}x${h}: tick label`).toBeTruthy()
      const value = texts.find((t) => t.s === '\u22121' && Math.abs(t.x - tick!.x) < 1)
      expect(value, `${w}x${h}: value label near the 270° tick`).toBeTruthy()
      expect(Math.abs(value!.y - tick!.y), `${w}x${h}`).toBeGreaterThan(14)
    }
  })

  it('keeps the usual places away from the trough', () => {
    expect(valueLabelY(100, true, 200, [90], 90)).toBe(84)
    expect(valueLabelY(100, false, 200, [90], 90)).toBe(117)
    expect(valueLabelY(184, false, 200, [90], 90)).toBe(168)
    expect(valueLabelY(184, false, 200, [300], 90)).toBe(201)
  })
})

describe('traced wave of the lesson', () => {
  const wave = (d: number[]) => d.length === 2 && d[0] === 4 && d[1] === 5

  it('keeps the wave whole and solid unless the lesson asks for the trace', () => {
    const plain = dashes(false, 90)
    expect(plain.clips).toEqual([])
    expect(plain.dash.filter(wave)).toEqual([])
  })

  it('draws the rest of the wave dashed and the travelled part solid, clipped at the point', () => {
    const early = dashes(true, 60)
    const late = dashes(true, 300)
    expect(early.dash.filter(wave)).toHaveLength(1)
    expect(early.clips).toHaveLength(1)
    expect(early.saves).toBe(early.restores)
    expect(late.clips).toHaveLength(1)
    // The clip grows with the angle: more of the wave is solid.
    expect(late.clips[0][2]).toBeGreaterThan(early.clips[0][2])
  })
})
