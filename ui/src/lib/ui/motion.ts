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
