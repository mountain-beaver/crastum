// Pan and zoom of the topic map: one transformed layer, screen = world * k + (x, y). Pure maths;
// the component only moves the layer.

export interface View {
  x: number
  y: number
  k: number
}

export interface Size {
  w: number
  h: number
}

export interface Box extends Size {
  x: number
  y: number
}

export const MIN_SCALE = 0.4
export const MAX_SCALE = 1.6
/** One press of a zoom button or key. */
export const ZOOM_STEP = 1.25

export const clampScale = (k: number) => Math.min(MAX_SCALE, Math.max(MIN_SCALE, k))

export const pan = (v: View, dx: number, dy: number): View => ({ x: v.x + dx, y: v.y + dy, k: v.k })

/** Zoom by `factor` keeping the point (px, py) of the viewport where it is. */
export function zoomAt(v: View, factor: number, px: number, py: number): View {
  const k = clampScale(v.k * factor)
  const r = k / v.k
  return { x: px - (px - v.x) * r, y: py - (py - v.y) * r, k }
}

/** The zoom factor of a wheel step with Ctrl (a trackpad pinch sends the same). */
export function wheelFactor(deltaY: number): number {
  return Math.exp(-Math.max(-50, Math.min(50, deltaY)) * 0.01)
}

/**
 * The whole content centred, never enlarged past 1. Content that does not fit at `min` starts
 * at the top left instead, so its first nodes are readable.
 */
export function fit(bounds: Box, size: Size, pad = 24, min = MIN_SCALE): View {
  if (bounds.w <= 0 || bounds.h <= 0) return { x: pad, y: pad, k: 1 }
  const k = clampScale(Math.max(min, Math.min(1, (size.w - 2 * pad) / bounds.w, (size.h - 2 * pad) / bounds.h)))
  const place = (start: number, length: number, room: number) => (length * k <= room - 2 * pad ? (room - length * k) / 2 : pad) - start * k
  return { x: place(bounds.x, bounds.w, size.w), y: place(bounds.y, bounds.h, size.h), k }
}

/** The smallest move that brings `box` (world) into the viewport; its start wins when it is larger. */
export function reveal(v: View, box: Box, size: Size, pad = 16): View {
  const shift = (from: number, length: number, room: number) => {
    if (from < pad) return pad - from
    const over = from + length - (room - pad)
    return over > 0 ? -Math.min(over, from - pad) : 0
  }
  return pan(v, shift(box.x * v.k + v.x, box.w * v.k, size.w), shift(box.y * v.k + v.y, box.h * v.k, size.h))
}

/** Panning never loses the map: at least `margin` pixels of it stay on screen. */
export function keepVisible(v: View, bounds: Box, size: Size, margin = 64): View {
  const clamp = (at: number, start: number, length: number, room: number) =>
    Math.min(room - margin - start * v.k, Math.max(margin - (start + length) * v.k, at))
  return { x: clamp(v.x, bounds.x, bounds.w, size.w), y: clamp(v.y, bounds.y, bounds.h, size.h), k: v.k }
}
