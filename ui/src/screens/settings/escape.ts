// What one press of Escape does in Settings, once no dialog, sheet or menu is open (those take
// the key first).

export type EscapeStep = 'none' | 'clear-filter' | 'list' | 'close'

export function escapeStep(s: { typing: boolean; filter: string; compact: boolean; home: boolean }): EscapeStep {
  if (s.filter) return 'clear-filter'
  // A field with something in it is never thrown away.
  if (s.typing) return 'none'
  // On a narrow window a section is a page under the list: one step up.
  return s.compact && !s.home ? 'list' : 'close'
}

const NOT_TEXT = ['button', 'checkbox', 'radio', 'range', 'file', 'submit', 'reset', 'color']

export function holdsInput(el: Element | null): boolean {
  if (!el) return false
  if (el instanceof HTMLTextAreaElement) return el.value !== ''
  if (el instanceof HTMLInputElement) return !NOT_TEXT.includes(el.type) && el.value !== ''
  return el instanceof HTMLElement && el.isContentEditable && el.textContent !== ''
}
