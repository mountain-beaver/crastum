import { afterEach, describe, expect, it } from 'vitest'
import { dueText, formatKilobytes, momentText, relativeTime } from '../format'
import { formatNumber, locale, t, tn } from '.'
import { languageOf } from './locale.svelte'

afterEach(() => locale.set('auto'))

describe('interface language', () => {
  it('reads Russian from the system language and English from anything else', () => {
    expect(languageOf('ru')).toBe('ru')
    expect(languageOf('ru-RU')).toBe('ru')
    expect(languageOf('RU-ua')).toBe('ru')
    for (const other of ['en-US', 'de', 'uk-UA', 'rue', '', undefined]) expect(languageOf(other)).toBe('en')
  })

  it('changes texts, dates and numbers at once', () => {
    const now = new Date(2026, 11, 22, 12, 0)
    expect(formatNumber(1234.5)).toBe('1,234.5')
    expect(relativeTime(new Date(2026, 11, 3), now)).toBe('3 Dec')
    locale.set('ru')
    expect(locale.current).toBe('ru')
    expect(formatNumber(1234.5)).toBe('1\u00A0234,5')
    expect(relativeTime(new Date(2026, 11, 3), now)).toBe('3 дек.')
    expect(momentText(new Date(2026, 11, 21, 23, 50), now)).toBe('пн, 21 дек., 23:50')
    locale.set('en')
    expect(momentText(new Date(2026, 11, 21, 23, 50), now)).toBe('Mon 21 Dec, 23:50')
  })

  it('counts days with the date beside them', () => {
    const now = new Date(2026, 11, 22, 12, 0)
    expect(dueText(new Date(2026, 11, 25, 9, 0), now)).toBe('in 3 days, Fri 25 Dec')
    expect(tn('settings.sync.stopped', 1, { reason: 'Broken.' })).toContain('1 computer cannot')
    expect(formatKilobytes(1536)).toBe('1.5 KB')
    expect(t('action.retry')).toBe('Retry')
  })
})
