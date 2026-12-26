// Canvas drawing of the lesson scenes. Colours are read from the design tokens at draw time,
// so a theme change only needs a redraw. Pure drawing: no timers and no frames of its own.
import type { SceneSpec, SceneState } from '../../lib/demo'
import { num, point } from './format'

export interface Palette {
  plot: string
  projection: string
  grid: string
  axis: string
  label: string
  ground: string
  font: string
}

let cached: { key: string; palette: Palette } | null = null

/** The scene colours, read again when `key` (the colour scheme) changes. */
export function readPalette(key: string): Palette {
  if (cached?.key === key) return cached.palette
  const s = getComputedStyle(document.documentElement)
  const v = (name: string) => s.getPropertyValue(name).trim()
  const palette: Palette = {
    plot: v('--plot'),
    projection: v('--projection'),
    grid: v('--line'),
    axis: v('--control-border'),
    label: v('--text-muted'),
    ground: v('--surface-sunken'),
    font: v('--font-sans'),
  }
  cached = { key, palette }
  return palette
}

/** Maps a pointer position (CSS px in the canvas) to a slider value, or null outside the plot. */
export type Seek = (x: number, y: number) => number | null

interface Pen {
  g: CanvasRenderingContext2D
  p: Palette
}

function line(pen: Pen, x1: number, y1: number, x2: number, y2: number, color: string, width = 1, dash: number[] = []) {
  const { g } = pen
  g.beginPath()
  g.moveTo(x1, y1)
  g.lineTo(x2, y2)
  g.setLineDash(dash)
  g.lineWidth = width
  g.strokeStyle = color
  g.stroke()
  g.setLineDash([])
}

function dot(pen: Pen, x: number, y: number, r: number, color: string, alpha = 1) {
  const { g } = pen
  g.globalAlpha = alpha
  g.beginPath()
  g.arc(x, y, r, 0, Math.PI * 2)
  g.fillStyle = color
  g.fill()
  g.globalAlpha = 1
}

function text(pen: Pen, s: string, x: number, y: number, color: string, align: CanvasTextAlign = 'center', size = 11) {
  const { g, p } = pen
  g.font = `${size}px ${p.font}`
  g.textAlign = align
  g.textBaseline = 'middle'
  g.fillStyle = color
  g.fillText(s, x, y)
}

/** The highlighted point: soft halo, solid dot, ground-coloured centre. */
function marker(pen: Pen, x: number, y: number) {
  dot(pen, x, y, 10, pen.p.projection, 0.18)
  dot(pen, x, y, 4.5, pen.p.projection)
  dot(pen, x, y, 1.8, pen.p.ground)
}

function dotGrid(pen: Pen, w: number, h: number, ox: number, oy: number) {
  const step = 16
  pen.g.fillStyle = pen.p.grid
  for (let x = ox % step; x < w; x += step)
    for (let y = oy % step; y < h; y += step) {
      pen.g.beginPath()
      pen.g.arc(x, y, 0.9, 0, Math.PI * 2)
      pen.g.fill()
    }
}

/**
 * Draws `state` of a scene into a canvas of `w`×`h` CSS pixels (the context is already scaled
 * to device pixels). Returns how a pointer position maps back to a slider value.
 */
export function drawScene(
  g: CanvasRenderingContext2D,
  w: number,
  h: number,
  spec: SceneSpec,
  state: SceneState,
  shown: SceneState,
  p: Palette,
  seekable: boolean,
  /** The wave is drawn up to the point only; the rest is dashed (the lesson). Graph scenes ignore it. */
  trace = false,
): Seek | null {
  g.clearRect(0, 0, w, h)
  const pen = { g, p }
  return spec.kind === 'circle' ? drawCircle(pen, w, h, spec, state, shown, trace) : drawGraph(pen, w, h, spec, state, shown, seekable)
}

// ---------------------------------------------------------------- unit circle and wave

/**
 * Where the value label of the wave point sits: above the point on the upper half, below it on
 * the lower half. Near the trough (270°) "below" is the row of the degree labels, so the value
 * moves above the point instead of printing over "270°".
 */
export function valueLabelY(py: number, above: boolean, tickRowY: number, tickXs: readonly number[], lx: number): number {
  if (above) return py - 16
  const below = py + 17
  const collides = Math.abs(below - tickRowY) < 13 && tickXs.some((x) => Math.abs(x - lx) < 24)
  return collides ? py - 16 : below
}

function drawCircle(pen: Pen, w: number, h: number, spec: SceneSpec, state: SceneState, shown: SceneState, trace: boolean): Seek {
  const { g, p } = pen
  const narrow = w < 480
  const pad = narrow ? 14 : 22
  const gap = narrow ? 34 : 48
  const labelH = 26
  // One vertical scale for both panels (C2): the wave's amplitude equals the circle's radius.
  // On wide stages the wave is the unrolled circle (360° spans 2πr) when that fits.
  // The wave gets at least 4.2 radii of width (3.4 on phones); beyond that the radius follows the height.
  const byHeight = (h - labelH - 2 * pad + 8) / 2
  const byWidth = (w - 2 * pad - gap) / (2 + (narrow ? 3.4 : 4.2))
  const r = Math.max(18, Math.min(byHeight, byWidth, 124))
  const cy = pad + r + 4
  const used = Math.min(w - 2 * pad, 2 * r + gap + 2 * Math.PI * r * 1.3)
  const left = (w - used) / 2
  const cx = left + r
  const b = cx + r + gap
  const e = left + used - 4
  const deg = state.value
  const a = (deg * Math.PI) / 180
  const px = cx + r * Math.cos(a)
  const py = cy - r * Math.sin(a)
  const wx = b + ((e - b) * (deg - spec.x.min)) / (spec.x.max - spec.x.min)

  dotGrid(pen, w, h, cx, cy)

  // Wave frame: quarter-turn gridlines with degree labels, dashed ±1 guides.
  spec.x.ticks.forEach((t, i) => {
    const x = b + ((e - b) * (t - spec.x.min)) / (spec.x.max - spec.x.min)
    if (i > 0) line(pen, x, cy - r - 6, x, cy + r + 6, p.grid)
    text(pen, `${num(t)}${spec.xUnit}`, x, cy + r + 16, p.label, 'center', narrow ? 10 : 11)
  })
  for (const s of [1, -1]) {
    line(pen, b, cy - s * r, e, cy - s * r, p.grid, 1, [3, 4])
    text(pen, num(s), b - 7, cy - s * r, p.label, 'right', narrow ? 10 : 11)
  }

  // Axes.
  line(pen, cx - r - 10, cy, e + 4, cy, p.axis)
  line(pen, cx, cy - r - 10, cx, cy + r + 10, p.axis)
  line(pen, b, cy - r - 8, b, cy + r + 8, p.axis)

  // Circle with a faint fill.
  g.beginPath()
  g.arc(cx, cy, r, 0, Math.PI * 2)
  g.globalAlpha = 0.06
  g.fillStyle = p.plot
  g.fill()
  g.globalAlpha = 0.75
  g.lineWidth = 1.5
  g.strokeStyle = p.plot
  g.stroke()
  g.globalAlpha = 1

  // Angle wedge and its symbol.
  const ar = Math.max(10, r * 0.3)
  g.beginPath()
  g.moveTo(cx, cy)
  g.arc(cx, cy, ar, 0, -a, true)
  g.closePath()
  g.globalAlpha = 0.16
  g.fillStyle = p.plot
  g.fill()
  g.globalAlpha = 1
  g.beginPath()
  g.arc(cx, cy, ar, 0, -a, true)
  g.lineWidth = 1.25
  g.strokeStyle = p.plot
  g.stroke()
  if (r >= 40 && deg > 18) text(pen, spec.param.symbol, cx + Math.cos(a / 2) * ar * 1.55, cy - Math.sin(a / 2) * ar * 1.55, p.plot, 'center', 13)

  // The wave, with a faint fill to the axis. In the lesson only the part the point has travelled
  // is solid and filled; the rest is a dashed outline (the GPT prototype's "future" path).
  const path = () => {
    g.beginPath()
    state.curve.forEach((q, i) => {
      const x = b + ((e - b) * (q.x - spec.x.min)) / (spec.x.max - spec.x.min)
      const y = cy - r * q.y
      if (i === 0) g.moveTo(x, y)
      else g.lineTo(x, y)
    })
  }
  if (trace) {
    path()
    g.setLineDash([4, 5])
    g.lineWidth = 1.7
    g.lineJoin = 'round'
    g.strokeStyle = p.axis
    g.stroke()
    g.setLineDash([])
    g.save()
    g.beginPath()
    g.rect(b - 2, 0, wx - b + 2, h)
    g.clip()
  }
  path()
  g.lineWidth = trace ? 2.8 : 2.25
  g.lineJoin = 'round'
  g.strokeStyle = p.plot
  g.stroke()
  g.lineTo(e, cy)
  g.lineTo(b, cy)
  g.closePath()
  g.globalAlpha = 0.08
  g.fillStyle = p.plot
  g.fill()
  g.globalAlpha = 1
  if (trace) g.restore()

  // Radius, height on the circle, projection across, height on the wave.
  line(pen, cx, cy, px, py, p.plot, 2)
  line(pen, px, cy, px, py, p.projection, 2.25)
  g.globalAlpha = 0.7
  line(pen, px, py, wx, py, p.projection, 1.2, [4, 4])
  g.globalAlpha = 1
  line(pen, wx, cy, wx, py, p.projection, 1.75)
  dot(pen, cx, cy, 2.5, p.label)
  marker(pen, px, py)
  marker(pen, wx, py)

  // Label of the wave point: the readout's value (D35), also while Play draws between steps.
  const lx = Math.min(Math.max(wx, b + 16), e - 16)
  const tickXs = spec.x.ticks.map((t) => b + ((e - b) * (t - spec.x.min)) / (spec.x.max - spec.x.min))
  text(pen, num(shown.output), lx, valueLabelY(py, Math.sin(a) >= 0, cy + r + 16, tickXs, lx), p.projection, 'center', 11)

  return (x, y) => {
    if (x < b - gap / 2) {
      const ang = (Math.atan2(cy - y, x - cx) * 180) / Math.PI
      return (ang + 360) % 360
    }
    const t = (x - b) / (e - b)
    return spec.x.min + Math.min(1, Math.max(0, t)) * (spec.x.max - spec.x.min)
  }
}

// ---------------------------------------------------------------- function graph

function drawGraph(pen: Pen, w: number, h: number, spec: SceneSpec, state: SceneState, shown: SceneState, seekable: boolean): Seek | null {
  const { g, p } = pen
  const narrow = w < 480
  const left = narrow ? 34 : 44
  const size = narrow ? 10 : 11
  // The x axis is named after its end, so the name never meets the curve or a tick.
  g.font = `${size}px ${p.font}`
  const right = Math.max(narrow ? 16 : 28, g.measureText(spec.axisNames.x).width + 16)
  const top = 26
  const bottom = 28
  const W = w - left - right
  const H = h - top - bottom
  const X = (x: number) => left + ((x - spec.x.min) / (spec.x.max - spec.x.min)) * W
  const Y = (y: number) => top + H - ((y - spec.y.min) / (spec.y.max - spec.y.min)) * H

  dotGrid(pen, w, h, X(0), Y(0))

  for (const t of spec.x.ticks) {
    line(pen, X(t), top, X(t), top + H, p.grid)
    text(pen, num(t) + spec.xUnit, X(t), top + H + 14, p.label, 'center', size)
  }
  for (const t of spec.y.ticks) {
    line(pen, left, Y(t), left + W, Y(t), p.grid)
    text(pen, num(t), left - 8, Y(t), p.label, 'right', size)
  }

  // Axes through zero when zero is inside the window, else along the frame.
  const ax = spec.x.min <= 0 && spec.x.max >= 0 ? X(0) : left
  const ay = spec.y.min <= 0 && spec.y.max >= 0 ? Y(0) : top + H
  line(pen, left, ay, left + W, ay, p.axis)
  line(pen, ax, top, ax, top + H, p.axis)
  text(pen, spec.axisNames.x, left + W + 8, ay, p.label, 'left', size)
  text(pen, spec.axisNames.y, ax + 8, top - 12, p.label, 'left', size)

  g.save()
  g.beginPath()
  g.rect(left, top - 6, W, H + 12)
  g.clip()
  if (spec.discrete) {
    // Whole-number inputs: one stem per value, the current one highlighted.
    for (const q of state.curve) {
      const current = Math.abs(q.x - state.point.x) < 1e-9
      if (current) continue
      g.globalAlpha = 0.85
      line(pen, X(q.x), ay, X(q.x), Y(q.y), p.plot, 2)
      dot(pen, X(q.x), Y(q.y), 3.5, p.plot)
      g.globalAlpha = 1
    }
    line(pen, X(state.point.x), ay, X(state.point.x), Y(state.point.y), p.projection, 2.25)
  } else {
    g.beginPath()
    state.curve.forEach((q, i) => (i === 0 ? g.moveTo(X(q.x), Y(q.y)) : g.lineTo(X(q.x), Y(q.y))))
    g.lineWidth = 2.25
    g.lineJoin = 'round'
    g.strokeStyle = p.plot
    g.stroke()
    // Dashed guides from the point to both axes.
    g.globalAlpha = 0.7
    line(pen, X(state.point.x), Y(state.point.y), X(state.point.x), ay, p.projection, 1.2, [4, 4])
    line(pen, X(state.point.x), Y(state.point.y), ax, Y(state.point.y), p.projection, 1.2, [4, 4])
    g.globalAlpha = 1
  }
  g.restore()

  const mx = X(state.point.x)
  const my = Y(state.point.y)
  marker(pen, mx, my)
  const label = point(shown.point.x, shown.point.y)
  const onRight = mx < left + W * 0.7
  const ly = my - 14 < top + 4 ? my + 16 : my - 14
  text(pen, label, mx + (onRight ? 10 : -10), ly, p.projection, onRight ? 'left' : 'right', 11)

  if (!seekable) return null
  return (x) => {
    const t = (x - left) / W
    return spec.x.min + Math.min(1, Math.max(0, t)) * (spec.x.max - spec.x.min)
  }
}
