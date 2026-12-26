// What follows the deletion of a topic, which leaves the list before the store has answered.
type Finish = (undo: boolean) => Promise<void>

/** One offer to undo at a time: the next one, or a toast that is gone, ends the deletion. */
export function undoOffer() {
  let pending: { toastId: number; finish: Finish } | null = null
  const end = () => {
    void pending?.finish(false)
    pending = null
  }
  return {
    hold(toastId: number, finish: Finish) {
      end()
      pending = { toastId, finish }
    },
    /** Called with the toast on screen. */
    settle(shown: number | undefined) {
      if (pending && pending.toastId !== shown) end()
    },
  }
}

/**
 * Whether the list may take the focus once the store has answered: nobody holds it, or it is in
 * the still empty field of Start, which the open topic gave way to.
 */
export function focusIsFree(active: Element | null, leftOpenTopic: boolean): boolean {
  if (!active || active === active.ownerDocument.body) return true
  return leftOpenTopic && active.getAttribute('data-testid') === 'start-input' && !(active as HTMLTextAreaElement).value
}
