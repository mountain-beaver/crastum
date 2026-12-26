// A3: motion tokens per D-50, and components animate only opacity/transform/colour through tokens.
import { readFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'
import { TOKENS, block, declarations, sourceFiles, stripComments, styleOf } from './files'

const css = readFileSync(TOKENS, 'utf8')
const root = block(css, ':root')
const ms = (v: string) => (v.endsWith('ms') ? parseFloat(v) : parseFloat(v) * 1000)

function reducedBlock(): Record<string, string> {
  const clean = stripComments(css)
  const at = clean.indexOf('@media (prefers-reduced-motion: reduce)')
  expect(at, 'tokens.css needs a prefers-reduced-motion block').toBeGreaterThan(-1)
  return block(clean.slice(at), ':root')
}

describe('motion tokens (D-50, D-112)', () => {
  it('durations: fast 120, base 160, panel 220, exits about 60 %', () => {
    expect(ms(root['--dur-fast'])).toBe(120)
    expect(ms(root['--dur-base'])).toBe(160)
    expect(ms(root['--dur-panel'])).toBe(220)
    for (const n of ['fast', 'base', 'panel']) {
      const ratio = ms(root[`--dur-${n}-exit`]) / ms(root[`--dur-${n}`])
      expect(ratio, `--dur-${n}-exit`).toBeGreaterThanOrEqual(0.55)
      expect(ratio, `--dur-${n}-exit`).toBeLessThanOrEqual(0.67)
    }
  })

  it('easing: the curves of DESIGN_SYSTEM.md §2, none with an overshoot', () => {
    const bezier = (n: string) => root[n].slice(root[n].indexOf('(') + 1, -1).split(',').map(Number)
    expect(bezier('--ease-out')).toEqual([0.2, 0, 0, 1])
    expect(bezier('--ease-spring')).toEqual([0.22, 1, 0.36, 1])
    expect(bezier('--ease-move')).toEqual([0.4, 0, 0.2, 1])
  })

  it('reduced motion collapses movement and keeps short fades', () => {
    const r = reducedBlock()
    for (const n of ['fast', 'base', 'panel'])
      for (const s of ['', '-exit']) {
        expect(ms(r[`--dur-${n}${s}`]), `--dur-${n}${s}`).toBeLessThanOrEqual(1)
        expect(ms(r[`--fade-${n}${s}`]), `--fade-${n}${s}`).toBeGreaterThan(0)
        expect(ms(r[`--fade-${n}${s}`]), `--fade-${n}${s}`).toBeLessThanOrEqual(100)
      }
  })

  it('every motion token a component names exists', () => {
    for (const f of sourceFiles(['.svelte', '.css']))
      for (const m of styleOf(f).matchAll(/var\((--(?:dur|fade|ease)-[\w-]+)/g)) expect(root, `${f.rel}: ${m[1]}`).toHaveProperty([m[1]])
  })
})

const ALLOWED = new Set([
  'opacity', 'transform', 'translate', 'scale', 'rotate', 'color', 'background-color', 'border-color',
  'outline-color', 'fill', 'stroke', 'box-shadow', 'visibility', 'text-decoration-color', 'overlay', 'display',
  // Disclosures reveal their height through a grid row, 0fr to 1fr (D-112).
  'clip-path', 'grid-template-rows',
])
const files = sourceFiles(['.svelte', '.css']).filter((f) => f.path !== TOKENS)

describe('components animate through tokens only', () => {
  for (const file of files) {
    it(file.rel, () => {
      const problems: string[] = []
      for (const d of declarations(styleOf(file))) {
        if (d.prop === 'backdrop-filter' || d.prop === '-webkit-backdrop-filter') problems.push('backdrop-filter (I18)')
        if (d.prop === 'transition-property')
          for (const p of d.value.split(',').map((s) => s.trim())) if (!ALLOWED.has(p)) problems.push(`animates ${p}`)
        if (d.prop === 'transition' || d.prop === 'animation' || d.prop.endsWith('-duration') || d.prop.endsWith('-delay')) {
          // Zero (0s, 0ms) is allowed: it means "no motion", for example a visibility switch.
          const times = d.value.replace(/var\([^)]*\)/g, '').match(/(?<![\w-])\d*\.?\d+m?s\b/g) ?? []
          if (times.some((x) => parseFloat(x) !== 0)) problems.push(`literal time in ${d.prop}: ${d.value}`)
        }
        if (d.prop === 'transition') {
          for (const part of d.value.split(/,(?![^(]*\))/)) {
            const prop = part.trim().split(/\s+/)[0]
            if (prop === 'none') continue
            if (!ALLOWED.has(prop)) problems.push(`animates ${prop}`)
          }
        }
        if (d.prop.startsWith('transition-timing') || d.prop === 'animation-timing-function')
          if (!/^var\(--ease-/.test(d.value)) problems.push(`literal easing: ${d.value}`)
      }
      expect(problems, file.rel).toEqual([])
    })
  }
})
