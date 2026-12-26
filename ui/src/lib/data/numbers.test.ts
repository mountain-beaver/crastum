import { describe, expect, it } from 'vitest'
import { formatAnswer, toggleSign } from './numbers'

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
