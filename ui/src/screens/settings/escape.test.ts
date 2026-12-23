import { describe, expect, it } from 'vitest'
import { escapeStep } from './escape'

const press = (over: Partial<Parameters<typeof escapeStep>[0]> = {}) =>
  escapeStep({ typing: false, filter: '', compact: false, home: false, ...over })

describe('Escape in Settings', () => {
  it('leaves Settings on a wide window', () => {
    expect(press()).toBe('close')
    expect(press({ home: true })).toBe('close')
  })

  it('clears a typed filter before anything else', () => {
    expect(press({ filter: 'gr', typing: true, compact: true })).toBe('clear-filter')
  })

  it('never leaves a field that holds text', () => {
    expect(press({ typing: true })).toBe('none')
  })

  it('goes up to the list from a section on a narrow window, then leaves', () => {
    expect(press({ compact: true })).toBe('list')
    expect(press({ compact: true, home: true })).toBe('close')
  })
})
