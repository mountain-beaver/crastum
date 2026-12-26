import { describe, expect, it } from 'vitest'
import { t, tn } from '.'
import { en } from './en'

describe('i18n', () => {
  it('fills placeholders', () => {
    expect(t('lesson.sample.question', { angle: 55 })).toBe('Height of the point at 55°')
    expect(t('app.pageTitle', { page: 'Lab' })).toBe('Lab · Crastum')
  })

  it('throws when a placeholder has no value', () => {
    // @ts-expect-error: the parameter object is required by the key's type
    expect(() => t('lesson.sample.question')).toThrow(/missing parameter "angle"/)
  })

  it('picks the plural form from the count', () => {
    expect(tn('plan.strip.weeks', 0)).toBe(t('plan.strip.weeks.other', { count: 0 }))
    expect(tn('plan.strip.weeks', 1)).toBe(t('plan.strip.weeks.one', { count: 1 }))
    expect(tn('plan.strip.weeks', 2)).toBe(t('plan.strip.weeks.other', { count: 2 }))
  })

  it('calls the product by its current name everywhere', () => {
    expect(Object.entries(en).filter(([, text]) => /\bAtlas\b/.test(text))).toEqual([])
  })

  it('returns plain messages', () => {
    expect(t('shell.skipToLesson')).toBe('Skip to lesson')
  })
})
