export interface TaskKeysOptions {
  /** Only act when focus is inside the container (never from document.body). */
  scoped?: boolean
  /** Called on Enter when there is no Next button (defaults to form.requestSubmit()). */
  onSubmit?: () => void
  /** Selector for the Next button shown after a verdict (defaults to '[data-testid=review-next]'). */
  nextSelector?: string
}

/** Leave native editing, evidence controls and open dialogs to the browser, and everything to
    Settings while they stand over the page. */
export function taskKeys(event: KeyboardEvent, container?: HTMLElement, options: TaskKeysOptions = {}) {
  if (!container || event.defaultPrevented || event.isComposing || event.repeat ||
      document.querySelector('[data-app-modal]') || event.ctrlKey || event.metaKey || event.altKey || event.shiftKey) return
  const target = event.target
  if (!(target instanceof HTMLElement)) return
  if (options.scoped ? !container.contains(target) : (!container.contains(target) && target !== document.body)) return
  if (target.closest('input, textarea, select, [contenteditable], [data-testid=evidence], [role=dialog], [role=menu]')) return
  const open = container.querySelector<HTMLButtonElement>('[data-testid=options-open]')
  const items = container.querySelectorAll<HTMLButtonElement>('[data-testid=choice], [data-testid=option]')
  if (/^[1-9]$/.test(event.key)) {
    if (open) return
    const option = items[Number(event.key) - 1]
    if (!option || option.disabled || option.getAttribute('aria-disabled') === 'true') return
    event.preventDefault()
    option.focus()
    option.click()
  } else if (event.key === 'Enter') {
    const choice = target.closest('[data-testid=choice], [data-testid=option]')
    if (target.closest('button, a, summary') && choice?.getAttribute('aria-pressed') !== 'true') return
    event.preventDefault()
    const next = container.querySelector<HTMLButtonElement>(options.nextSelector ?? '[data-testid=review-next]')
    if (!next) {
      if (open) {
        if (!open.disabled) open.click()
        return
      }
      if (options.onSubmit) options.onSubmit()
      else if (container instanceof HTMLFormElement) container.requestSubmit()
    }
    // A wrong answer's verdict stays for a moment: two quick Enters do not skip it.
    else if (!(Date.now() < Number(next.dataset.holdUntil))) next.click()
  }
}
