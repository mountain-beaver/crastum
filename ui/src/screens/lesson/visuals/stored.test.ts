import { describe, expect, it } from 'vitest'
import { asVisuals } from './stored'

const svgBlock = (title: string) => ({ kind: 'svg', title, svg: '<svg viewBox="0 0 10 10"><rect width="5" height="5"/></svg>' })
const plotBlock = (title: string) => ({
  kind: 'function_plot',
  title,
  expr: 'x^2',
  x: [-2, 2],
  y: [0, 4],
  points: [
    [-2, 4],
    [0, 0],
    [2, 4],
  ],
  table: [[0, 0]],
})
const sceneBlock = () => ({ kind: 'scene_update', scene: 'unit_circle', params: [30], marks: [] })

describe('asVisuals', () => {
  it('assigns index from the stored array position before sorting and filtering', () => {
    const raw = [
      { at: 30, block: { kind: 'bogus' } }, // invalid, skipped -> index 0
      { at: 20, block: svgBlock('Second in text') }, // index 1
      { at: 5, block: plotBlock('First in text') }, // index 2
      { at: 15, block: { kind: 'failed' } }, // index 3
    ]
    const out = asVisuals(raw, '012345678901234567890123456789')
    expect(out.map((v) => ({ index: v.index, at: v.at, kind: v.block.kind }))).toEqual([
      { index: 2, at: 5, kind: 'function_plot' },
      { index: 3, at: 15, kind: 'failed' },
      { index: 1, at: 20, kind: 'svg' },
    ])
  })

  it('attaches valid svg and function_plot redraws by original index', () => {
    const raw = [
      { at: 20, block: svgBlock('Old') },
      { at: 5, block: { kind: 'failed' } },
      { at: 10, block: plotBlock('Old plot') },
    ]
    const redraws = {
      '0': { block: svgBlock('New'), reason: 'hard_to_read' },
      '1': { block: plotBlock('Recovered'), reason: 'missing' },
      '2': { block: svgBlock('Now svg'), reason: 'wrong' },
    }
    const out = asVisuals(raw, '012345678901234567890123456789', redraws)
    expect(out.map((v) => v.index)).toEqual([1, 2, 0])
    expect(out[0].redraw).toEqual({ block: plotBlock('Recovered'), reason: 'missing' })
    expect(out[1].redraw).toEqual({ block: svgBlock('Now svg'), reason: 'wrong' })
    expect(out[2].redraw).toEqual({ block: svgBlock('New'), reason: 'hard_to_read' })
  })

  it('ignores invalid redraws and redraws on scene_update', () => {
    const raw = [
      { at: 1, block: sceneBlock() },
      { at: 2, block: svgBlock('A') },
      { at: 3, block: svgBlock('B') },
      { at: 4, block: svgBlock('C') },
    ]
    const redraws = {
      '0': { block: svgBlock('Not allowed on scene'), reason: 'wrong' },
      '1': { block: sceneBlock(), reason: 'mistake' },
      '2': { block: { kind: 'failed' }, reason: 'mistake' },
      '3': { block: svgBlock('Bad reason'), reason: 'bogus' },
    }
    const out = asVisuals(raw, '12345', redraws)
    expect(out).toHaveLength(4)
    for (const v of out) expect(v.redraw).toBeUndefined()
  })

  it('ignores non-object redraws values', () => {
    const raw = [{ at: 1, block: svgBlock('A') }]
    for (const bad of [null, undefined, 'x', 42, []]) {
      const out = asVisuals(raw, '12345', bad)
      expect(out[0].redraw).toBeUndefined()
    }
  })
})
