import { describe, expect, it } from 'vitest'
import { formatCoordinate, formatKilobytes, momentText, relativeTime } from './format'

describe('formatCoordinate', () => {
  it('rounds to four decimals', () => {
    expect(formatCoordinate(0.8191520442889918)).toBe('0.8192')
    expect(formatCoordinate(-0.5)).toBe('-0.5000')
    expect(formatCoordinate(1)).toBe('1.0000')
  })

  it('never shows negative zero', () => {
    expect(formatCoordinate(-0)).toBe('0.0000')
    expect(formatCoordinate(-0.00001)).toBe('0.0000')
  })

  it('rounds halves symmetrically around zero', () => {
    expect(formatCoordinate(0.00005)).toBe('0.0001')
    expect(formatCoordinate(-0.00005)).toBe('-0.0001')
  })

  it('rejects non-finite input', () => {
    expect(() => formatCoordinate(Number.NaN)).toThrow(RangeError)
  })
})

describe('relativeTime', () => {
  const now = new Date(2026, 11, 16, 12, 0, 0) // Wednesday
  const ago = (m: number) => new Date(now.getTime() - m * 60_000)
  it('covers the sidebar forms', () => {
    expect(relativeTime(ago(0), now)).toBe('now')
    expect(relativeTime(ago(32), now)).toBe('32m')
    expect(relativeTime(ago(120), now)).toBe('2h')
    expect(relativeTime(ago(60 * 22), now)).toBe('Yesterday')
    expect(relativeTime(ago(60 * 24 * 2 + 300), now)).toBe('Mon')
    expect(relativeTime(ago(60 * 24 * 9), now)).toBe('7 Dec')
  })
})

describe('formatKilobytes', () => {
  it('never shows 0 KB for something stored', () => {
    expect(formatKilobytes(0)).toBe('0 KB')
    expect(formatKilobytes(12)).toBe('< 1 KB')
    expect(formatKilobytes(1023)).toBe('< 1 KB')
    expect(formatKilobytes(1024)).toBe('1 KB')
    expect(formatKilobytes(1536)).toBe('1.5 KB')
  })
})

describe('momentText', () => {
  it('gives the clock today and names an earlier day', () => {
    const now = new Date(2026, 11, 22, 14, 30)
    expect(momentText(new Date(2026, 11, 22, 9, 5), now)).toBe('09:05')
    expect(momentText(new Date(2026, 11, 21, 23, 50), now)).toBe('Mon 21 Dec, 23:50')
  })
})
