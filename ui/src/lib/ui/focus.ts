// Focus helpers shared by the drawer, dialogs and sheets.

const FOCUSABLE = [
  'a[href]',
  'button:not([disabled])',
  'input:not([disabled]):not([type="hidden"])',
  'select:not([disabled])',
  'textarea:not([disabled])',
  'summary',
  '[tabindex]:not([tabindex="-1"])',
].join(',')

/** Keyboard-reachable elements inside `root`, in tab order of the DOM. */
export function focusables(root: HTMLElement): HTMLElement[] {
  return [...root.querySelectorAll<HTMLElement>(FOCUSABLE)].filter((el) => {
    if (el.closest('[inert]')) return false
    if (el.tabIndex < 0) return false
    const style = getComputedStyle(el)
    return style.visibility !== 'hidden' && el.getClientRects().length > 0
  })
}

/**
 * Keeps Tab and Shift+Tab inside `root` (a modal layer). Returns the keydown handler so
 * callers can attach it to the layer element. Roving groups (one tab stop) work as usual.
 */
export function trapTab(root: HTMLElement, e: KeyboardEvent) {
  if (e.key !== 'Tab' || e.defaultPrevented) return
  const items = focusables(root)
  if (items.length === 0) {
    e.preventDefault()
    return
  }
  const first = items[0]
  const last = items[items.length - 1]
  const current = document.activeElement as HTMLElement | null
  const inside = current ? root.contains(current) : false
  if (e.shiftKey && (current === first || !inside)) {
    e.preventDefault()
    last.focus()
  } else if (!e.shiftKey && (current === last || !inside)) {
    e.preventDefault()
    first.focus()
  }
}

/** Focuses `el` if it is still in the document (focus return after a layer closes). */
export function restoreFocus(el: Element | null) {
  if (el instanceof HTMLElement && el.isConnected && !el.closest('[inert]')) el.focus({ preventScroll: true })
}
