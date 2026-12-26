// @vitest-environment jsdom
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'
import { BRAND_MARK_PATH, BRAND_MARK_VIEWBOX } from '../lib/icons/brand-mark'

// Vitest runs with ui/ as its folder.
const file = (path: string) => readFileSync(join(process.cwd(), path), 'utf8')
const page = new DOMParser().parseFromString(file('index.html'), 'text/html')

describe('the frame drawn before the script', () => {
  it('has the brand mark and name, and nothing to focus or to read out', () => {
    const boot = page.getElementById('boot')!
    expect(boot.getAttribute('aria-hidden')).toBe('true')
    expect(boot.querySelector('svg')?.getAttribute('viewBox')).toBe(BRAND_MARK_VIEWBOX)
    expect(boot.querySelector('path')?.getAttribute('d')).toBe(BRAND_MARK_PATH)
    expect(boot.textContent?.trim()).toBe('Crastum')
    expect(boot.querySelector('a, button, input, [tabindex]')).toBeNull()
  })

  it('runs no inline script or style (CSP)', () => {
    expect(page.querySelector('style, [style], script:not([src])')).toBeNull()
  })

  it('knows that the learner hid the sidebar', () => {
    const run = () => new Function(file('public/frame-init.js'))()
    localStorage.clear()
    run()
    expect(document.documentElement.dataset.sidebar).toBeUndefined()
    localStorage.setItem('atlas.demo.sidebar', 'collapsed')
    run()
    expect(document.documentElement.dataset.sidebar).toBe('collapsed')
  })
})
