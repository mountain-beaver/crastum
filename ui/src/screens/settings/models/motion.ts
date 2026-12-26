// Motion of AI & Tutor (D-127): the old phrase leaves upwards, the new one comes from below in
// parts, a panel opens by its grid row. Reduced motion: short fades only.
import { cubicIn, quintOut } from 'svelte/easing'
import type { TransitionConfig } from 'svelte/transition'
import { prefersReducedMotion } from '../../../lib/ui/motion'

const fade = (duration: number): TransitionConfig => ({ duration, css: (t) => `opacity: ${t}` })

export function enter(_: Element, { part = 0 } = {}): TransitionConfig {
  if (prefersReducedMotion()) return fade(80)
  return { delay: 110 + part * 35, duration: 260, easing: quintOut, css: (t, u) => `opacity: ${t}; transform: translateY(${u * 14}px)` }
}

export function leave(_: Element): TransitionConfig {
  if (prefersReducedMotion()) return fade(0)
  return { duration: 110, easing: cubicIn, css: (t, u) => `opacity: ${t}; transform: translateY(${u * -8}px)` }
}

export function unfold(_: Element): TransitionConfig {
  if (prefersReducedMotion()) return fade(80)
  return { duration: 220, easing: quintOut, css: (t) => `grid-template-rows: ${t}fr; opacity: ${t}` }
}

export function fold(_: Element): TransitionConfig {
  if (prefersReducedMotion()) return fade(0)
  return { duration: 140, easing: quintOut, css: (t) => `grid-template-rows: ${t}fr; opacity: ${t}` }
}

export const moveMs = () => (prefersReducedMotion() ? 0 : 260)
