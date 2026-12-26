// Motion helpers. Durations come from the CSS tokens (lib/design/tokens.css); JS only waits.

/** Longest transition (duration + delay) currently set on `el`, in ms. */
export function transitionMs(el: Element): number {
  const s = getComputedStyle(el)
  const list = (v: string) => v.split(',').map((x) => (x.trim().endsWith('ms') ? parseFloat(x) : parseFloat(x) * 1000))
  const d = list(s.transitionDuration)
  const delay = list(s.transitionDelay)
  let max = 0
  for (let i = 0; i < Math.max(d.length, delay.length); i++) max = Math.max(max, (d[i % d.length] || 0) + (delay[i % delay.length] || 0))
  return max
}

/** Resolves after `el`'s current transition has run (or at once when there is none). */
export function afterTransition(el: Element): Promise<void> {
  const ms = transitionMs(el)
  return new Promise((resolve) => (ms > 0 ? setTimeout(resolve, ms + 20) : resolve()))
}

/** Two animation frames: lets the browser paint the start state before a transition. */
export function nextFrame(): Promise<void> {
  return new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(() => resolve())))
}

export function prefersReducedMotion(): boolean {
  return typeof matchMedia === 'function' && matchMedia('(prefers-reduced-motion: reduce)').matches
}

// A choice made in a dialog (delete, a search result) is acted on at the press: the layer that
// closes for it plays no exit, so nothing is left to catch the second click of a double click.

let atOnce = false
let release: (() => void) | null = null

/** Call before closing the layer in which the learner chose. */
export function actAtOnce(target: EventTarget | null = typeof window === 'undefined' ? null : window): void {
  atOnce = true
  if (target) swallowRepeatClicks(target)
}

/** Read by the layer that closes: true once after `actAtOnce`. */
export function takeAtOnce(): boolean {
  const now = atOnce
  atOnce = false
  return now
}

/** Keeps the further clicks of a double click from the page, until the next first press. */
function swallowRepeatClicks(target: EventTarget): void {
  release?.()
  const types = ['mousedown', 'mouseup', 'click', 'dblclick']
  const stop = (e: Event) => {
    if ((e as MouseEvent).detail > 1) {
      e.preventDefault()
      e.stopImmediatePropagation()
    } else if (e.type === 'mousedown') release?.()
  }
  for (const type of types) target.addEventListener(type, stop, true)
  release = () => {
    for (const type of types) target.removeEventListener(type, stop, true)
    release = null
  }
}
