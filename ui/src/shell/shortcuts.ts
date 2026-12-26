// One source of truth for keyboard shortcuts (V5): read by both Settings -> InterfacePanel and
// the ShortcutsDialog opened with `?` or from Ctrl+K.

export const SHORTCUTS = [
  { label: 'settings.shortcut.search', keys: ['mod', 'K'] },
  { label: 'lesson.find.open', keys: ['mod', 'F'] },
  { label: 'settings.shortcut.newSession', keys: ['alt', 'N'] },
  { label: 'settings.shortcut.sidebar', keys: ['mod', 'B'] },
  { label: 'settings.shortcut.settings', keys: ['mod', ','] },
  { label: 'settings.shortcuts', keys: ['?'] },
  { label: 'settings.shortcut.find', keys: ['/'] },
  { label: 'settings.shortcut.send', keys: ['enter'] },
  { label: 'settings.shortcut.newLine', keys: ['shift', 'enter'] },
  { label: 'settings.shortcut.close', keys: ['escape'] },
] as const

/** True when `?` is pressed outside text fields and without modifier keys (Shift is allowed). */
export function isShortcutsTrigger(event: KeyboardEvent): boolean {
  if (event.defaultPrevented || event.isComposing || event.repeat) return false
  if (event.ctrlKey || event.metaKey || event.altKey) return false
  if (event.key !== '?') return false
  const target = event.target
  if (target instanceof HTMLElement && target.closest('input, textarea, select, [contenteditable]')) return false
  return true
}
