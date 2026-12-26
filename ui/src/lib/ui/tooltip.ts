// Tooltip attachment: `<button {@attach tooltip(text)}>`. Shows after --delay-tooltip (400 ms)
// on mouse hover and on keyboard or script focus; never on touch. Escape, pointer down, blur
// and leave hide it. One shared element, placed in the open dialog when there is one (top layer).
import type { Attachment } from 'svelte/attachments'

let tip: HTMLDivElement | null = null
let owner: HTMLElement | null = null
let timer: ReturnType<typeof setTimeout> | undefined
/** Target whose show() is pending in `timer`. */
let pendingFor: HTMLElement | null = null

// WCAG 1.4.13: Escape dismisses the tooltip wherever focus is (also hover-only tooltips).
function onDocKey(e: KeyboardEvent) {
  if (e.key === 'Escape' && owner) hideTooltip()
}

function delayMs(): number {
  const v = getComputedStyle(document.documentElement).getPropertyValue('--delay-tooltip').trim()
  return v.endsWith('ms') ? parseFloat(v) : parseFloat(v) * 1000 || 400
}

function element(): HTMLDivElement {
  if (!tip) {
    tip = document.createElement('div')
    tip.id = 'atlas-tooltip'
    tip.className = 'atlas-tooltip'
    tip.setAttribute('role', 'tooltip')
    tip.hidden = true
  }
  return tip
}

function place(target: HTMLElement) {
  const el = element()
  const host = target.closest('dialog[open]') ?? document.body
  if (el.parentElement !== host) host.appendChild(el)
  const r = target.getBoundingClientRect()
  const t = el.getBoundingClientRect()
  const gap = 6
  let top = r.bottom + gap
  if (top + t.height > window.innerHeight - 4) top = r.top - gap - t.height
  let left = r.left + r.width / 2 - t.width / 2
  left = Math.max(4, Math.min(left, window.innerWidth - t.width - 4))
  el.style.setProperty('left', `${Math.round(left)}px`)
  el.style.setProperty('top', `${Math.round(top)}px`)
}

function show(target: HTMLElement, text: string) {
  pendingFor = null
  if (!target.isConnected) return
  const el = element()
  owner = target
  el.textContent = text
  el.hidden = false
  el.dataset.state = 'closed'
  place(target)
  if (target.getAttribute('aria-label') !== text) target.setAttribute('aria-describedby', el.id)
  document.addEventListener('keydown', onDocKey, true)
  requestAnimationFrame(() => {
    if (owner === target) el.dataset.state = 'open'
  })
}

export function hideTooltip() {
  clearTimeout(timer)
  pendingFor = null
  document.removeEventListener('keydown', onDocKey, true)
  if (!tip || tip.hidden) return
  owner?.removeAttribute('aria-describedby')
  owner = null
  tip.hidden = true
  tip.dataset.state = 'closed'
}

export function tooltip(text: string): Attachment<HTMLElement> {
  return (target) => {
    let pointerFocus = false
    const schedule = () => {
      clearTimeout(timer)
      pendingFor = target
      timer = setTimeout(() => show(target, text), delayMs())
    }
    const onEnter = (e: PointerEvent) => {
      if (e.pointerType === 'mouse' && matchMedia('(hover: hover)').matches) schedule()
    }
    const onDown = () => {
      pointerFocus = true
      hideTooltip()
    }
    const onFocus = () => {
      if (!pointerFocus) schedule()
      pointerFocus = false
    }
    target.addEventListener('pointerenter', onEnter)
    target.addEventListener('pointerleave', hideTooltip)
    target.addEventListener('pointerdown', onDown)
    target.addEventListener('focus', onFocus)
    target.addEventListener('blur', hideTooltip)
    if (owner === target && tip) tip.textContent = text
    return () => {
      if (owner === target || pendingFor === target) hideTooltip()
      target.removeEventListener('pointerenter', onEnter)
      target.removeEventListener('pointerleave', hideTooltip)
      target.removeEventListener('pointerdown', onDown)
      target.removeEventListener('focus', onFocus)
      target.removeEventListener('blur', hideTooltip)
    }
  }
}
