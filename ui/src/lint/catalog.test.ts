// A4: the catalog is split per area and merged without collisions; keys are namespaced by area.
import { describe, expect, it } from 'vitest'
import { AREAS, areaCatalogs, en } from '../lib/i18n/en'

const COMMON_PREFIXES = ['common.', 'app.', 'action.', 'error.', 'time.']

describe('i18n catalog', () => {
  it('has one file per area', () => {
    expect([...AREAS].sort()).toEqual(
      ['common', 'shell', 'lesson', 'course', 'plan', 'practice', 'lab', 'library', 'skills', 'settings', 'tutor'].sort(),
    )
  })
  it('merges every area without collisions', () => {
    const total = Object.values(areaCatalogs).reduce((n, c) => n + Object.keys(c).length, 0)
    expect(Object.keys(en).length).toBe(total)
  })
  it.each(Object.entries(areaCatalogs))('%s keys carry the area prefix', (area, catalog) => {
    const prefixes = area === 'common' ? COMMON_PREFIXES : [`${area}.`]
    for (const key of Object.keys(catalog)) expect(prefixes.some((p) => key.startsWith(p)), key).toBe(true)
  })
  it('has no empty messages and no straight apostrophes or hyphen-minus as a minus', () => {
    for (const [key, value] of Object.entries(en)) {
      expect(value.trim(), key).not.toBe('')
      expect(value, `${key}: use ’ instead of '`).not.toMatch(/\w'\w/)
      expect(value, `${key}: use − (U+2212) for minus`).not.toMatch(/(^|\s)-\d/)
    }
  })
  it('has no em dash and no project jargon (stage numbers, 05b) in learner text', () => {
    for (const [key, value] of Object.entries(en)) {
      expect(value, `${key}: no em dash`).not.toMatch(/—/)
      expect(value, `${key}: say what happens, not which build stage brings it`).not.toMatch(/\bstages?\s*\d|\b0\d[a-z]\b/i)
    }
  })
})
