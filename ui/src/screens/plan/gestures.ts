// Drag, wheel and two-finger gestures of the map. A drag that starts on a node pans and does not
// open it.
import type { Attachment } from 'svelte/attachments'
import { wheelFactor } from './viewport'

interface Moves {
  pan(dx: number, dy: number): void
  /** Zoom by `factor` around a point of the element. */
  zoom(factor: number, x: number, y: number): void
}

/** Pointer travel before a press counts as a drag. */
const SLOP = 4

export function panZoom(moves: Moves, scrollZoom = false): Attachment<HTMLElement> {
  return (el) => {
    const pointers = new Map<number, { x: number; y: number }>()
    let start = { x: 0, y: 0 }
    let dragged = false

    const local = (x: number, y: number) => {
      const r = el.getBoundingClientRect()
      return { x: x - r.left, y: y - r.top }
    }
    const down = (e: PointerEvent) => {
      if (e.button !== 0) return
      if (!pointers.size) {
        dragged = false
        start = { x: e.clientX, y: e.clientY }
      }
      pointers.set(e.pointerId, { x: e.clientX, y: e.clientY })
    }
    const move = (e: PointerEvent) => {
      const before = pointers.get(e.pointerId)
      if (!before) return
      const now = { x: e.clientX, y: e.clientY }
      const other = [...pointers].find(([id]) => id !== e.pointerId)?.[1]
      if (!dragged && !other && Math.hypot(now.x - start.x, now.y - start.y) < SLOP) return
      if (!dragged) {
        dragged = true
        // The pointer may already be gone (a cancelled touch): the drag works without capture.
        try {
          el.setPointerCapture(e.pointerId)
        } catch {
          /* no capture */
        }
      }
      pointers.set(e.pointerId, now)
      if (!other) {
        // The first move after the slop includes the travel up to it.
        moves.pan(now.x - before.x, now.y - before.y)
        return
      }
      const was = Math.hypot(before.x - other.x, before.y - other.y)
      const is = Math.hypot(now.x - other.x, now.y - other.y)
      const mid = local((now.x + other.x) / 2, (now.y + other.y) / 2)
      moves.pan((now.x - before.x) / 2, (now.y - before.y) / 2)
      if (was > 0 && is > 0) moves.zoom(is / was, mid.x, mid.y)
    }
    const up = (e: PointerEvent) => void pointers.delete(e.pointerId)
    const click = (e: MouseEvent) => {
      // detail 0 is a keyboard click: never the end of a drag.
      if (dragged && e.detail !== 0) {
        e.preventDefault()
        e.stopPropagation()
      }
      dragged = false
    }
    const wheel = (e: WheelEvent) => {
      e.preventDefault()
      // Lines (Firefox with a mouse) to pixels.
      const unit = e.deltaMode === 1 ? 16 : 1
      const at = local(e.clientX, e.clientY)
      if (scrollZoom || e.ctrlKey || e.metaKey) moves.zoom(wheelFactor(e.deltaY * unit), at.x, at.y)
      else if (e.shiftKey && !e.deltaX) moves.pan(-e.deltaY * unit, 0)
      else moves.pan(-e.deltaX * unit, -e.deltaY * unit)
    }

    el.addEventListener('pointerdown', down)
    el.addEventListener('pointermove', move)
    el.addEventListener('pointerup', up)
    el.addEventListener('pointercancel', up)
    el.addEventListener('lostpointercapture', up)
    el.addEventListener('click', click, true)
    el.addEventListener('wheel', wheel, { passive: false })
    return () => {
      el.removeEventListener('pointerdown', down)
      el.removeEventListener('pointermove', move)
      el.removeEventListener('pointerup', up)
      el.removeEventListener('pointercancel', up)
      el.removeEventListener('lostpointercapture', up)
      el.removeEventListener('click', click, true)
      el.removeEventListener('wheel', wheel)
    }
  }
}
