// One highlight for a whole list (D-127): it slides to the row under the pointer or the
// keyboard focus instead of every row lighting up by itself. Styles: `.glide` in app.css.
//
//   <div class="glide-list" {@attach glide}> <button data-glide>…</button> … </div>

import { prefersReducedMotion } from './motion'

/** Where the highlight goes for a row, relative to its list. */
export function glideBox(row: { offsetTop: number; offsetHeight: number }): { y: number; height: number } {
  return { y: row.offsetTop, height: row.offsetHeight }
}

export function glide(list: HTMLElement): () => void {
  const mark = document.createElement('i')
  mark.className = 'glide'
  mark.setAttribute('aria-hidden', 'true')
  list.prepend(mark)
  let shown = false

  function to(target: EventTarget | null) {
    const row = target instanceof Element ? target.closest<HTMLElement>('[data-glide]') : null
    if (!row || !list.contains(row)) return
    const { y, height } = glideBox(row)
    // The first row gets it in place: a highlight that flies in from the top says nothing.
    mark.classList.toggle('still', !shown || prefersReducedMotion())
    mark.style.height = `${height}px`
    mark.style.transform = `translateY(${y}px)`
    if (!shown) void mark.offsetWidth
    mark.classList.add('on')
    shown = true
  }
  function hide() {
    mark.classList.remove('on')
    shown = false
  }
  const over = (e: PointerEvent) => {
    if (e.pointerType !== 'touch') to(e.target)
  }
  const focus = (e: FocusEvent) => {
    if (e.target instanceof Element && e.target.matches(':focus-visible')) to(e.target)
  }
  const blur = (e: FocusEvent) => {
    if (!(e.relatedTarget instanceof Node && list.contains(e.relatedTarget))) hide()
  }
  list.addEventListener('pointerover', over)
  list.addEventListener('pointerleave', hide)
  list.addEventListener('focusin', focus)
  list.addEventListener('focusout', blur)
  return () => {
    list.removeEventListener('pointerover', over)
    list.removeEventListener('pointerleave', hide)
    list.removeEventListener('focusin', focus)
    list.removeEventListener('focusout', blur)
    mark.remove()
  }
}
