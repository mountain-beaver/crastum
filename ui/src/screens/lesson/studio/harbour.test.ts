import { describe, expect, it } from 'vitest'
import { HARBOUR_COLOURS, harbourSvg, type HarbourColours } from './harbour'

const colours = Object.fromEntries(HARBOUR_COLOURS.map((name) => [name, `c-${name}`])) as HarbourColours

describe('the still picture of the harbour', () => {
  it('is the same picture every time, with numbers only', () => {
    const one = harbourSvg({ width: 700, graph: 292, ride: true, colours })
    expect(one).toBe(harbourSvg({ width: 700, graph: 292, ride: true, colours }))
    expect(one).not.toMatch(/NaN|undefined|var\(/)
    expect(one.match(/<(path|rect|circle|ellipse)\b/g)!.length).toBeGreaterThan(500)
  })

  it('leaves the side of the graph to the night and its grid', () => {
    const svg = harbourSvg({ width: 700, graph: 292, ride: true, colours })
    expect(svg).toContain('<rect x="296" width="404" height="300" fill="c-night"/>')
    expect(svg.endsWith('<rect x="296" width="404" height="300" fill="url(#grid)"/></svg>')).toBe(true)
  })

  it('has no harbour behind the unit circle', () => {
    const svg = harbourSvg({ width: 700, graph: 292, ride: false, colours })
    expect(svg).not.toContain('url(#sky)')
    expect(svg).toContain('<rect x="0" width="700" height="300" fill="url(#grid)"/>')
  })
})
