// @vitest-environment jsdom
import { describe, expect, it } from 'vitest'
import { SHORTCUTS, isShortcutsTrigger } from './shortcuts'

describe('isShortcutsTrigger', () => {
  it('triggers on ? outside text fields, including with Shift', () => {
    const button = document.createElement('button')
    document.body.replaceChildren(button)
    const ev = new KeyboardEvent('keydown', { key: '?', shiftKey: true, bubbles: true, cancelable: true })
    Object.defineProperty(ev, 'target', { value: button })
    expect(isShortcutsTrigger(ev)).toBe(true)
  })

  it('ignores ? inside input, textarea, select and contenteditable elements', () => {
    for (const tag of ['input', 'textarea', 'select'] as const) {
      const el = document.createElement(tag)
      document.body.replaceChildren(el)
      const ev = new KeyboardEvent('keydown', { key: '?', shiftKey: true, bubbles: true, cancelable: true })
      Object.defineProperty(ev, 'target', { value: el })
      expect(isShortcutsTrigger(ev)).toBe(false)
    }

    const editable = document.createElement('div')
    editable.setAttribute('contenteditable', 'true')
    document.body.replaceChildren(editable)
    const ev = new KeyboardEvent('keydown', { key: '?', shiftKey: true, bubbles: true, cancelable: true })
    Object.defineProperty(ev, 'target', { value: editable })
    expect(isShortcutsTrigger(ev)).toBe(false)
  })

  it('ignores ? with Ctrl, Meta, Alt, repeat or other keys', () => {
    expect(isShortcutsTrigger(new KeyboardEvent('keydown', { key: '?', ctrlKey: true }))).toBe(false)
    expect(isShortcutsTrigger(new KeyboardEvent('keydown', { key: '?', metaKey: true }))).toBe(false)
    expect(isShortcutsTrigger(new KeyboardEvent('keydown', { key: '?', altKey: true }))).toBe(false)
    expect(isShortcutsTrigger(new KeyboardEvent('keydown', { key: '?', repeat: true }))).toBe(false)
    expect(isShortcutsTrigger(new KeyboardEvent('keydown', { key: '/' }))).toBe(false)
  })
})

describe('SHORTCUTS', () => {
  it('includes ? in the single shared shortcut list', () => {
    expect(SHORTCUTS.some((s) => s.keys.length === 1 && s.keys[0] === '?')).toBe(true)
  })
})
