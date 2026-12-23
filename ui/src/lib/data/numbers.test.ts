import { describe, expect, it } from 'vitest'
import { formatAnswer, parseAnswer, toggleSign } from './numbers'

describe('parseAnswer', () => {
  it('reads plain numbers, decimal commas and typographic minus', () => {
    expect(parseAnswer('12')).toBe(12)
    expect(parseAnswer(' -3,5 ')).toBe(-3.5)
    expect(parseAnswer('−3.5')).toBe(-3.5)
    expect(parseAnswer('.5')).toBe(0.5)
    expect(parseAnswer('4.')).toBe(4)
  })
  it('rejects empty and non-numeric input', () => {
    for (const bad of ['', ' ', '-', '−', 'abc', '1e3', '1 2', '--1', '1,2,3', '0x10', 'Infinity']) {
      expect(parseAnswer(bad), JSON.stringify(bad)).toBeNull()
    }
  })
})

describe('formatAnswer', () => {
  it('uses the typographic minus and never shows minus zero', () => {
    expect(formatAnswer(-6)).toBe('−6')
    expect(formatAnswer(-0)).toBe('0')
    expect(formatAnswer(2.5)).toBe('2.5')
  })
})

describe('toggleSign', () => {
  it('adds and removes the leading minus', () => {
    expect(toggleSign('')).toBe('−')
    expect(toggleSign('12')).toBe('−12')
    expect(toggleSign('−12')).toBe('12')
    expect(toggleSign('-12')).toBe('12')
  })
})
