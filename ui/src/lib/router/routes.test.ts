import { describe, expect, it } from 'vitest'
import { NAV_AREAS, formatRoute, parseRoute } from './routes'

describe('routes', () => {
  it('parses areas, tabs and fallbacks', () => {
    expect(parseRoute('lesson')).toEqual({ area: 'lesson', tab: null })
    expect(parseRoute('plan/route')).toEqual({ area: 'plan', tab: 'route' })
    expect(parseRoute('plan')).toEqual({ area: 'plan', tab: 'map' })
    expect(parseRoute('plan/today', () => 'confidence')).toEqual({ area: 'plan', tab: 'confidence' })
    expect(parseRoute('skills/4')).toEqual({ area: 'skills', tab: '4' })
    expect(parseRoute('nowhere')).toBeNull()
    expect(parseRoute('__proto__')).toBeNull()
    expect(parseRoute('')).toBeNull()
  })
  it('round-trips', () => {
    expect(parseRoute('start')).toEqual({ area: 'start', tab: null })
    for (const p of ['lesson', 'start', 'lab/ohm', 'lab/solids', 'settings/data']) expect(formatRoute(parseRoute(p)!)).toBe(p)
  })

  it('keeps three study areas in the navigation (D-105)', () => {
    expect(NAV_AREAS).toEqual(['practice', 'plan', 'lab'])
    expect(parseRoute('settings/advanced')).toEqual({ area: 'settings', tab: 'advanced' })
    expect(parseRoute('start')).toEqual({ area: 'start', tab: null })
  })

  it('opens Settings on its first section where there is no narrow window', () => {
    expect(parseRoute('settings')).toEqual({ area: 'settings', tab: 'models' })
    expect(parseRoute('settings/privacy')).toEqual({ area: 'settings', tab: 'privacy' })
  })
})
