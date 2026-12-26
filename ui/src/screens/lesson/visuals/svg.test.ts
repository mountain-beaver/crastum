// @vitest-environment jsdom
import { beforeEach, describe, expect, it } from 'vitest'
import { SVG_VECTORS, dangers } from '../../../lib/ui/xss.fixture'
import { cleanSvg } from './svg'

const SVG_NS = 'http://www.w3.org/2000/svg'
const win = window as Window & { pwned?: unknown }

const DIAGRAM = `<svg viewBox="0 0 140 90">
  <defs>
    <marker id="arrow" viewBox="0 0 10 10" refX="8" refY="5" markerWidth="6" markerHeight="6" orient="auto">
      <path d="M0 0 L10 5 L0 10 Z" fill="#333333"/>
    </marker>
  </defs>
  <g transform="translate(10 10)">
    <rect x="0" y="0" width="40" height="24" fill="none" stroke="#333333" stroke-width="2"/>
    <line x1="40" y1="12" x2="110" y2="12" stroke="#333333" marker-end="url(#arrow)"/>
    <text x="20" y="60" font-size="12" text-anchor="middle">A <tspan font-weight="bold">B</tspan></text>
  </g>
</svg>`

describe('cleanSvg', () => {
  beforeEach(() => {
    delete win.pwned
  })

  it('keeps a real diagram, prefixes markers and follows references', () => {
    const out = cleanSvg(DIAGRAM, 'd1-')
    expect(out).not.toBeNull()
    const svg = out as SVGSVGElement
    expect(svg.namespaceURI).toBe(SVG_NS)
    expect(svg.getAttribute('viewBox')).toBe('0 0 140 90')

    const marker = svg.querySelector('marker')
    expect(marker?.getAttribute('id')).toBe('d1-arrow')
    const line = svg.querySelector('line')
    expect(line?.getAttribute('marker-end')).toBe('url(#d1-arrow)')
    expect(line?.getAttribute('stroke')).toBe('#333333')

    const group = svg.querySelector('g')
    expect(group?.getAttribute('transform')).toBe('translate(10 10)')
    const rect = svg.querySelector('rect')
    expect(rect?.getAttribute('fill')).toBe('none')
    expect(rect?.getAttribute('stroke-width')).toBe('2')

    const text = svg.querySelector('text')
    expect(text?.textContent).toBe('A B')
    expect(text?.getAttribute('text-anchor')).toBe('middle')
    expect(svg.querySelector('tspan')?.getAttribute('font-weight')).toBe('bold')
    expect(dangers(svg)).toEqual([])
  })

  it('handles every hostile vector as null or harmless', () => {
    for (const [i, vector] of SVG_VECTORS.entries()) {
      const out = cleanSvg(vector, `v${i}-`)
      if (out) {
        // In a host element: the root itself is looked at too.
        const host = document.createElement('div')
        host.append(out)
        document.body.append(host)
        expect(dangers(host), `vector ${i}: ${vector}`).toEqual([])
        host.remove()
      }
      expect(win.pwned, `vector ${i}: ${vector}`).toBeUndefined()
    }
  })

  it('cuts absurd nesting instead of running out of stack', () => {
    const deep = `<svg viewBox="0 0 10 10"><rect width="5" height="5"/>${'<g>'.repeat(3000)}<rect width="1" height="1"/>${'</g>'.repeat(3000)}</svg>`
    const out = cleanSvg(deep, 'n-')
    expect(out?.querySelectorAll('rect')).toHaveLength(1)
    expect(out!.querySelectorAll('g').length).toBeLessThan(30)
  })

  it('refuses DOCTYPE, entities and non-SVG text', () => {
    expect(cleanSvg('<!DOCTYPE svg><svg viewBox="0 0 10 10"><rect width="5" height="5"/></svg>', 'x-')).toBeNull()
    expect(cleanSvg('<!DOCTYPE svg [<!ENTITY x "y">]><svg viewBox="0 0 10 10"><text>&x;</text></svg>', 'x-')).toBeNull()
    expect(cleanSvg('<svg viewBox="0 0 10 10"><?xml-stylesheet href="x"?><rect width="5" height="5"/></svg>', 'x-')).toBeNull()
    expect(cleanSvg('plain text', 'x-')).toBeNull()
    expect(cleanSvg('', 'x-')).toBeNull()
    expect(cleanSvg(`<svg viewBox="0 0 10 10"><rect width="5" height="5"/></svg>${' '.repeat(64 * 1024)}`, 'x-')).toBeNull()
  })

  it('gives two prefixes different marker names', () => {
    const a = cleanSvg(DIAGRAM, 'a-')
    const b = cleanSvg(DIAGRAM, 'b-')
    expect(a).not.toBeNull()
    expect(b).not.toBeNull()
    const ida = (a as SVGSVGElement).querySelector('marker')?.getAttribute('id')
    const idb = (b as SVGSVGElement).querySelector('marker')?.getAttribute('id')
    expect(ida).toBe('a-arrow')
    expect(idb).toBe('b-arrow')
    expect(ida).not.toBe(idb)
    expect((a as SVGSVGElement).querySelector('line')?.getAttribute('marker-end')).toBe('url(#a-arrow)')
    expect((b as SVGSVGElement).querySelector('line')?.getAttribute('marker-end')).toBe('url(#b-arrow)')
  })

  it('drops a marker reference that names no marker in the drawing', () => {
    const out = cleanSvg(
      '<svg viewBox="0 0 10 10"><line x1="0" y1="0" x2="5" y2="5" marker-end="url(#missing)"/></svg>',
      'p-',
    )
    expect(out).not.toBeNull()
    expect((out as SVGSVGElement).querySelector('line')?.hasAttribute('marker-end')).toBe(false)
  })

  it('builds a viewBox from width and height and removes the root size', () => {
    const out = cleanSvg('<svg width="100" height="50" x="3" y="4"><rect width="5" height="5"/></svg>', 'p-')
    expect(out).not.toBeNull()
    const svg = out as SVGSVGElement
    expect(svg.getAttribute('viewBox')).toBe('0 0 100 50')
    for (const name of ['width', 'height', 'x', 'y']) expect(svg.hasAttribute(name), name).toBe(false)
  })

  it('returns null for a drawing without shapes', () => {
    expect(cleanSvg('<svg viewBox="0 0 10 10"><g><defs></defs></g></svg>', 'p-')).toBeNull()
    expect(cleanSvg('<svg viewBox="0 0 10 10"><defs><marker id="m"></marker></defs></svg>', 'p-')).toBeNull()
    expect(cleanSvg('<svg viewBox="0 0 10 10"></svg>', 'p-')).toBeNull()
    expect(cleanSvg('<svg><rect width="5" height="5"/></svg>', 'p-')).toBeNull()
  })

  it('is idempotent apart from the prefix', () => {
    const first = cleanSvg(DIAGRAM, 'p-')
    expect(first).not.toBeNull()
    const html = (first as SVGSVGElement).outerHTML
    const second = cleanSvg(html, 'q-')
    expect(second).not.toBeNull()
    expect((second as SVGSVGElement).outerHTML.replaceAll('q-p-', 'p-')).toBe(html)
  })
})

describe('markers', () => {
  it('do not use markers, directly or by inheritance, and long host names keep working', () => {
    const name = `v0123456789-${'n'.repeat(40)}`.slice(0, 51)
    const svg = cleanSvg(
      `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 9 9"><defs><g marker-end="url(#${name})"><marker id="m0"><path d="M0 0L1 1" marker-end="url(#${name})"/></marker></g><marker id="${name}"><path d="M0 0L1 1"/></marker></defs><path d="M0 0L9 9" marker-mid="url(#m0)" marker-end="url(#${name})"/></svg>`,
      'p-',
    )
    expect(svg?.querySelectorAll('marker')).toHaveLength(2)
    for (const m of svg?.querySelectorAll('marker') ?? []) {
      expect(m.getAttribute('marker-end')).toBe('none')
      expect(m.querySelector('path')?.hasAttribute('marker-end')).toBe(false)
    }
    const line = svg?.querySelector(':scope > path')
    expect(line?.getAttribute('marker-end')).toBe(`url(#p-${name})`)
    expect(line?.hasAttribute('marker-mid')).toBe(false)
  })
})
