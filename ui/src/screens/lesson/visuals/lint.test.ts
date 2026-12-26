// @vitest-environment jsdom
import { describe, expect, it } from 'vitest'
import {
  analyzeDiagram,
  enlargeViewBox,
  formatViewBox,
  hasOverlap,
  hasSmallText,
  lintSvg,
  parseViewBox,
  relativeMatrix,
  transformBox,
  solid,
  isSlanted,
  type Box,
  type Matrix2D,
} from './lint'

const IDENTITY: Matrix2D = { a: 1, b: 0, c: 0, d: 1, e: 0, f: 0 }

describe('transformBox and relativeMatrix', () => {
  it('handles translation, scaling and 90-degree rotation', () => {
    const box: Box = { x: 10, y: 20, width: 40, height: 10 }
    const scaled: Matrix2D = { a: 2, b: 0, c: 0, d: 3, e: 5, f: -10 }
    expect(transformBox(box, scaled)).toEqual({ x: 25, y: 50, width: 80, height: 30 })

    // 90 deg rotation around origin: (x, y) -> (-y, x)
    const rot90: Matrix2D = { a: 0, b: 1, c: -1, d: 0, e: 0, f: 0 }
    expect(transformBox(box, rot90)).toEqual({ x: -30, y: 10, width: 10, height: 40 })
  })

  it('computes relative matrix from root and element CTMs', () => {
    const root: Matrix2D = { a: 2, b: 0, c: 0, d: 2, e: 10, f: 20 }
    const el: Matrix2D = { a: 2, b: 0, c: 0, d: 2, e: 30, f: 60 }
    const rel = relativeMatrix(root, el)
    expect(rel).toEqual({ a: 1, b: 0, c: 0, d: 1, e: 10, f: 20 })
  })

  it('rejects zero, negative, or non-finite boxes', () => {
    expect(transformBox({ x: 0, y: 0, width: 0, height: 10 }, IDENTITY)).toBeNull()
    expect(transformBox({ x: 0, y: 0, width: 10, height: -2 }, IDENTITY)).toBeNull()
    expect(transformBox({ x: NaN, y: 0, width: 10, height: 10 }, IDENTITY)).toBeNull()
  })
})

describe('enlargeViewBox', () => {
  const vb: Box = { x: 0, y: 0, width: 200, height: 100 }

  it('returns undefined when everything fits inside the viewBox', () => {
    expect(enlargeViewBox(vb, [{ x: 10, y: 10, width: 180, height: 80 }])).toBeUndefined()
    expect(enlargeViewBox(vb, [{ x: -0.2, y: 0, width: 200.4, height: 100 }])).toBeUndefined()
  })

  it('enlarges on overflowing sides with padding', () => {
    const out = enlargeViewBox(vb, [{ x: -20, y: 10, width: 60, height: 20 }])
    expect(out).toBeDefined()
    expect(out!.x).toBeLessThan(-20)
    expect(out!.y).toBe(0)
    expect(out!.x + out!.width).toBeCloseTo(200, 5)
    expect(out!.height).toBe(100)
  })

  it('caps enlargement at twice the original viewBox in each direction', () => {
    const out = enlargeViewBox(vb, [{ x: -500, y: -300, width: 1500, height: 900 }])
    expect(out).toBeDefined()
    expect(out!.width).toBeCloseTo(400, 5)
    expect(out!.height).toBeCloseTo(200, 5)
  })

  it('parses and formats viewBox strings', () => {
    const parsed = parseViewBox(' -10, 5 200 100 ')
    expect(parsed).toEqual({ x: -10, y: 5, width: 200, height: 100 })
    expect(formatViewBox(parsed!)).toBe('-10 5 200 100')
    expect(parseViewBox('0 0 0 100')).toBeNull()
  })
})

describe('hasOverlap', () => {
  it('flags two text boxes intersecting by more than 20% of the smaller one', () => {
    expect(
      hasOverlap([
        { text: 'Force', box: { x: 0, y: 0, width: 50, height: 20 } },
        { text: 'Mass', box: { x: 35, y: 0, width: 40, height: 20 } }, // 15*20 = 300 / 800 = 37.5%
      ]),
    ).toBe(true)
  })

  it('does not flag barely touching or small intersections (<= 20%)', () => {
    expect(
      hasOverlap([
        { text: 'A', box: { x: 0, y: 0, width: 50, height: 20 } },
        { text: 'B', box: { x: 46, y: 0, width: 50, height: 20 } }, // 4*20 = 80 / 1000 = 8%
      ]),
    ).toBe(false)
  })

  it('ignores empty texts, zero boxes and identical duplicates at the same place', () => {
    expect(
      hasOverlap([
        { text: '   ', box: { x: 0, y: 0, width: 50, height: 20 } },
        { text: 'Label', box: { x: 0, y: 0, width: 50, height: 20 } },
        { text: 'Label', box: { x: 1, y: 0.5, width: 50, height: 20 } },
        { text: 'Zero', box: { x: 0, y: 0, width: 0, height: 20 } },
      ]),
    ).toBe(false)
  })
})

describe('hasSmallText and analyzeDiagram', () => {
  it('flags labels rendered below 9 CSS px at the current width', () => {
    const items = [{ text: 'x', box: { x: 10, y: 10, width: 12, height: 14 }, fontSize: 12 }]
    expect(hasSmallText(items, 1)).toBe(false) // 12 px
    expect(hasSmallText(items, 0.5)).toBe(true) // 6 px
    expect(hasSmallText(items, 0)).toBe(false) // zero scale: judge nothing
  })

  it('judges nothing for invalid viewBox or zero rendered width', () => {
    const vb: Box = { x: 0, y: 0, width: 400, height: 200 }
    const res = analyzeDiagram(vb, [{ text: 'tiny', box: { x: 10, y: 10, width: 5, height: 5 }, fontSize: 5 }], [], 0)
    expect(res).toEqual({ overlap: false, small: false })
  })

  it('judges nothing for a detached SVG node', async () => {
    const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg')
    svg.setAttribute('viewBox', '0 0 100 100')
    expect(await lintSvg(svg)).toEqual({ overlap: false, small: false })
  })
})

describe('lines and slanted texts', () => {
  it('counts a straight line outside the drawing', () => {
    const axis = solid({ x: 0, y: 50, width: 140, height: 0 })
    expect(enlargeViewBox({ x: 0, y: 0, width: 100, height: 100 }, [axis])?.width).toBeGreaterThan(140)
    expect(solid({ x: 0, y: 0, width: 0, height: 0 }).width).toBe(0)
  })

  it('does not judge slanted texts as overlapping', () => {
    const turn = (deg: number) => {
      const r = (deg * Math.PI) / 180
      return { a: Math.cos(r), b: Math.sin(r), c: -Math.sin(r), d: Math.cos(r), e: 0, f: 0 }
    }
    expect([0, 90, 180, 270].map((d) => isSlanted(turn(d)))).toEqual([false, false, false, false])
    expect(isSlanted(turn(45))).toBe(true)
    const box = { x: 0, y: 0, width: 40, height: 40 }
    const pair = [{ text: 'a', box }, { text: 'b', box }]
    expect(hasOverlap(pair)).toBe(true)
    expect(hasOverlap(pair.map((p) => ({ ...p, slanted: true })))).toBe(false)
  })
})
