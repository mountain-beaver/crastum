import { describe, expect, it } from 'vitest'
import { placeNames } from './names'

describe('names of points', () => {
  it('stand on the right while there is room', () => {
    expect(placeNames([{ x: 100, y: 50, text: 'cat' }], [], 300)).toEqual([{ x: 113, y: 55, anchor: 'start' }])
  })

  it('go to the left at the edge and beside another point', () => {
    expect(placeNames([{ x: 290, y: 50, text: 'cat' }], [], 300)[0].anchor).toBe('end')
    expect(placeNames([{ x: 100, y: 50, text: 'cat' }], [{ x: 120, y: 50 }], 300)[0].anchor).toBe('end')
  })

  it('do not cover each other when points are close', () => {
    const [a, b, c] = placeNames([{ x: 150, y: 80, text: 'watches' }, { x: 150, y: 91, text: 'the roof' }, { x: 60, y: 90, text: 'and' }], [], 300)
    expect([a.anchor, b.anchor, c.anchor]).toEqual(['start', 'end', 'end'])
  })
})
