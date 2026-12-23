// E8 / D-51: WCAG AA contrast of the colour tokens in both themes (text 4.5:1, non-text 3:1),
// and Auto uses exactly the light values when the system prefers light.
import { readFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'
import { TOKENS, block, contrast } from './files'

const css = readFileSync(TOKENS, 'utf8')
const themes = {
  dark: block(css, ":root,\n:root[data-theme='dark']"),
  light: block(css, ":root[data-theme='light']"),
}
const auto = block(css.slice(css.indexOf('@media (prefers-color-scheme: light)')), ":root[data-theme='auto']")

const GROUNDS = ['--bg', '--bg-sidebar', '--surface', '--surface-raised']
const TEXT = ['--text', '--text-muted', '--fg-nav', '--accent-text', '--flare', '--aqua', '--success', '--danger', '--warning']
const NON_TEXT = ['--control-border', '--focus-ring', '--accent']
const PAIRS: [string, string, number][] = [
  ['--on-primary', '--primary', 4.5],
  ['--tooltip-text', '--tooltip-bg', 4.5],
  ['--text', '--selected', 4.5],
  ['--text', '--hover', 4.5],
  ['--text-muted', '--hover', 4.5],
  ['--fg-nav', '--selected', 4.5],
  ['--fg-nav', '--hover', 4.5],
  ['--accent-text', '--accent-soft', 4.5],
  ['--flare', '--flare-soft', 4.5],
  ['--text', '--flare-soft', 4.5],
  ['--tag-current-text', '--tag-current-bg', 4.5],
  ['--tag-success-text', '--tag-success-bg', 4.5],
  ['--tag-warning-text', '--tag-warning-bg', 4.5],
  ['--tag-neutral-text', '--tag-neutral-bg', 4.5],
  ['--plot', '--surface-sunken', 3],
  ['--plot', '--bg-stage', 3],
  ['--projection', '--bg-stage', 3],
  ['--projection', '--surface-sunken', 3],
  ['--control-border', '--surface-sunken', 3],
  ['--switch-thumb', '--accent', 3],
  ['--switch-thumb-off', '--switch-off', 3],
  ['--focus-ring', '--hover', 3],
  ['--focus-ring', '--selected', 3],
]

function hex(theme: Record<string, string>, name: string): string {
  const v = theme[name]
  expect(v, `${name} missing`).toBeDefined()
  expect(v, `${name} must be a hex colour`).toMatch(/^#[0-9a-fA-F]{6}$/)
  return v
}

describe.each(Object.entries(themes))('%s theme', (name, theme) => {
  it.each(TEXT)('%s reaches 4.5:1 on every ground', (fg) => {
    for (const bg of GROUNDS) {
      const r = contrast(hex(theme, fg), hex(theme, bg))
      expect(r, `${name}: ${fg} on ${bg} = ${r.toFixed(2)}`).toBeGreaterThanOrEqual(4.5)
    }
  })
  it.each(NON_TEXT)('%s reaches 3:1 on every ground', (fg) => {
    for (const bg of GROUNDS) {
      const r = contrast(hex(theme, fg), hex(theme, bg))
      expect(r, `${name}: ${fg} on ${bg} = ${r.toFixed(2)}`).toBeGreaterThanOrEqual(3)
    }
  })
  it.each(PAIRS)('%s on %s', (fg, bg, min) => {
    const r = contrast(hex(theme, fg), hex(theme, bg))
    expect(r, `${name}: ${fg} on ${bg} = ${r.toFixed(2)}`).toBeGreaterThanOrEqual(min)
  })
})

describe('knowledge map categories (D-63)', () => {
  // Each --map-* mark aliases a theme colour that reaches 3:1 on every ground (the
  // "no evidence" outline used the 1.4:1 divider line before, acceptance of stage 04).
  const marks = [...css.matchAll(/^\s*(--map-[a-z-]+):\s*var\((--[a-z-]+)\);/gm)].filter((m) => !m[1].endsWith('-bg'))
  it('lists the categories', () => expect(marks.length).toBeGreaterThanOrEqual(6))
  it.each(marks.map((m) => [m[1], m[2]]))('%s uses %s, a colour checked at 3:1 or more', (_, target) => {
    expect([...TEXT, ...NON_TEXT]).toContain(target)
  })
})

describe('reference palette and themes', () => {
  it('dark keeps the values of docs/mvp-v2/DESIGN_SYSTEM.md', () => {
    const d = themes.dark
    expect([d['--bg-sidebar'], d['--bg'], d['--surface'], d['--line'], d['--text'], d['--plot'], d['--projection']]).toEqual([
      '#17181C', '#121316', '#1C1E24', '#26282D', '#D4D7DE', '#7C9CFF', '#4CC9B0',
    ])
  })
  it('light has a paper ground and white cards', () => {
    expect([themes.light['--bg'], themes.light['--surface']]).toEqual(['#FCFCFD', '#FFFFFF'])
  })
  it('no name is both a size and a colour (D-96)', () => {
    const base = block(css, ':root')
    for (const name of Object.keys(themes.dark)) expect(base[name], name).toBeUndefined()
  })
  it('both themes define the same tokens', () => {
    expect(Object.keys(themes.light).sort()).toEqual(Object.keys(themes.dark).sort())
  })
  it('Auto under a light system preference equals the light theme', () => {
    expect(auto).toEqual(themes.light)
  })
})
