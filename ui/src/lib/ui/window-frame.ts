// The window without a system title bar (D-126): the host says so before the page runs, on Linux
// and Windows only. The web demo and macOS have a bar of their own.
import { getCurrentWindow } from '@tauri-apps/api/window'

declare global {
  interface Window {
    __CRASTUM_OWN_FRAME__?: boolean
  }
}

export const ownFrame = typeof window !== 'undefined' && window.__CRASTUM_OWN_FRAME__ === true

/** How far the pointer goes before a press is a move. Tauri's own drag region starts at once, and
 * the window manager then swallows the second press of a double click. */
const MOVE_PX = 4
const CONTROLS = 'button, a, input, select, textarea, [role="button"], [contenteditable="true"]'

/** Makes a bar the handle of the window: it moves the window, a double click maximizes it. Its
 * buttons and fields stay what they are. */
export function windowHandle(bar: HTMLElement): (() => void) | void {
  if (!ownFrame) return
  let from: { x: number; y: number } | null = null
  const free = (e: Event) => e.target instanceof Element && !e.target.closest(CONTROLS)
  const down = (e: PointerEvent) => {
    from = e.button === 0 && e.pointerType === 'mouse' && free(e) ? { x: e.clientX, y: e.clientY } : null
  }
  const move = (e: PointerEvent) => {
    if (!from || !(e.buttons & 1) || Math.hypot(e.clientX - from.x, e.clientY - from.y) < MOVE_PX) return
    from = null
    void getCurrentWindow().startDragging()
  }
  const up = () => (from = null)
  const twice = (e: MouseEvent) => {
    if (free(e)) void getCurrentWindow().toggleMaximize()
  }
  bar.addEventListener('pointerdown', down)
  bar.addEventListener('pointermove', move)
  bar.addEventListener('pointerup', up)
  bar.addEventListener('dblclick', twice)
  return () => {
    bar.removeEventListener('pointerdown', down)
    bar.removeEventListener('pointermove', move)
    bar.removeEventListener('pointerup', up)
    bar.removeEventListener('dblclick', twice)
  }
}
