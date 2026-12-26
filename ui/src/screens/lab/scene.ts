// Canvas 2D drawing of the solids (reference/DESIGN.md "Scene invariants"): a ring at height q·h
// has the points (ρ cos θ, q h, ρ sin θ), is rotated around the vertical axis, projected with an
// elevation angle, and translucent faces are sorted by depth. No 3D library. Colours are read
// from the design tokens at draw time, so a theme change only needs a redraw.
import { t } from '../../lib/i18n'
import { fmt, sliceRadius, type Dims } from './model'

export interface View {
  /** Rotation around the vertical axis, radians. */
  yaw: number
  /** Elevation above the horizon, radians. */
  pitch: number
}

export const DEFAULT_VIEW: View = { yaw: 0.4, pitch: 0.36 }
export const PITCH_MIN = 0.04
export const PITCH_MAX = 1.3

export function clampPitch(p: number): number {
  return Math.min(PITCH_MAX, Math.max(PITCH_MIN, p))
}

export interface Palette {
  plot: string
  projection: string
  text: string
  muted: string
  ground: string
  font: string
}

/** Reads the scene colours from the CSS tokens of the current theme. */
export function readPalette(): Palette {
  const css = getComputedStyle(document.documentElement)
  const token = (name: string) => css.getPropertyValue(name).trim()
  return {
    plot: token('--plot'),
    projection: token('--projection'),
    text: token('--text-strong'),
    muted: token('--text-muted'),
    ground: token('--bg-stage'),
    font: token('--font-sans') || 'sans-serif',
  }
}

const SEGMENTS = 72
const TAU = Math.PI * 2
/** Half of the widest solid (radius 5) plus the room of the radius label on the right. */
const WORLD_W = 10
const WORLD_H = 13.4
const LABEL_ROOM = 58

type Pt = readonly [x: number, y: number, depth: number]

/** Scale (px per cm) that fits the largest solid, so changing a slider visibly changes the size. */
export function sceneScale(w: number, h: number): number {
  return Math.max(4, Math.min((w - 24 - LABEL_ROOM) / WORLD_W, (h - 28) / WORLD_H))
}

export function drawScene(ctx: CanvasRenderingContext2D, w: number, h: number, d: Dims, view: View, pal: Palette): void {
  ctx.clearRect(0, 0, w, h)
  if (w < 40 || h < 40) return
  const s = sceneScale(w, h)
  const cx = w / 2 - LABEL_ROOM / 2
  const cy = h / 2
  const co = Math.cos(view.pitch)
  const si = Math.sin(view.pitch)
  const cyaw = Math.cos(view.yaw)
  const syaw = Math.sin(view.yaw)
  const q = d.slice / 100

  const project = (x: number, y: number, z: number): Pt => {
    const X = x * cyaw - z * syaw
    const Z = z * cyaw + x * syaw
    return [cx + s * X, cy + s * ((d.height / 2 - y) * co + Z * si), Z * co + y * si]
  }
  const ringPoint = (theta: number, f: number): Pt => {
    const r = sliceRadius(d, f * 100)
    return project(r * Math.cos(theta), f * d.height, r * Math.sin(theta))
  }
  const ring = (f: number): Pt[] => Array.from({ length: SEGMENTS + 1 }, (_, i) => ringPoint((i * TAU) / SEGMENTS, f))

  const path = (pts: readonly Pt[], close = false) => {
    ctx.beginPath()
    pts.forEach(([x, y], i) => (i ? ctx.lineTo(x, y) : ctx.moveTo(x, y)))
    if (close) ctx.closePath()
  }
  const paint = (colour: string, alpha: number, fill: boolean, width = 1) => {
    ctx.globalAlpha = alpha
    if (fill) {
      ctx.fillStyle = colour
      ctx.fill()
    } else {
      ctx.lineWidth = width
      ctx.strokeStyle = colour
      ctx.stroke()
    }
  }
  ctx.lineJoin = 'round'
  ctx.lineCap = 'round'

  // Ground grid under the model.
  for (let i = -5; i <= 5; i++) {
    path([project(i, 0, -5), project(i, 0, 5)])
    paint(pal.plot, 0.12, false)
    path([project(-5, 0, i), project(5, 0, i)])
    paint(pal.plot, 0.12, false)
  }

  // Base disc, then the side faces from far to near.
  path(ring(0), true)
  paint(pal.plot, 0.14, true)
  const faces = Array.from({ length: SEGMENTS }, (_, i) => {
    const a = (i * TAU) / SEGMENTS
    const b = ((i + 1) * TAU) / SEGMENTS
    const mid = (a + b) / 2
    return {
      pts: [ringPoint(a, 0), ringPoint(a, 1), ringPoint(b, 1), ringPoint(b, 0)] as const,
      depth: ringPoint(mid, 0.5)[2],
      light: Math.cos(mid + view.yaw - 2.6),
    }
  }).sort((p, r) => p.depth - r.depth)
  for (const f of faces) {
    path(f.pts, true)
    paint(pal.plot, 0.1 + 0.08 * (f.light + 1) * 0.5, true)
  }

  // Generator lines and parallel rings every 10 % of the height.
  for (let i = 0; i < 24; i++) {
    path([ringPoint((i * TAU) / 24, 0), ringPoint((i * TAU) / 24, 1)])
    paint(pal.plot, 0.2, false)
  }
  for (let i = 1; i < 10; i++) {
    path(ring(i / 10))
    paint(pal.plot, 0.14, false)
  }
  // The outline carries the shape: the base rim and the two silhouette generators stay strong.
  path(ring(0))
  paint(pal.plot, 0.85, false, 1.25)
  for (const edge of [-view.yaw, Math.PI - view.yaw]) {
    path([ringPoint(edge, 0), ringPoint(edge, 1)])
    paint(pal.plot, 0.9, false, 1.25)
  }
  path(ring(1), true)
  paint(pal.plot, 0.12, true)
  path(ring(1))
  paint(pal.plot, 0.95, false, 1.5)

  // Axis and the current slice with its radius.
  const centre = project(0, d.height * q, 0)
  ctx.setLineDash([4, 4])
  path([project(0, 0, 0), project(0, d.height, 0)])
  paint(pal.muted, 0.75, false)
  ctx.setLineDash([])
  path(ring(q), true)
  paint(pal.projection, 0.24, true)
  path(ring(q))
  paint(pal.projection, 1, false, 2)
  const rim = ringPoint(-view.yaw, q)
  path([centre, rim])
  paint(pal.projection, 1, false, 1.75)
  ctx.globalAlpha = 1
  ctx.fillStyle = pal.projection
  ctx.beginPath()
  ctx.arc(centre[0], centre[1], 3, 0, TAU)
  ctx.fill()

  // Radius label to the right of the rim, on a ground-coloured chip so no line crosses the text.
  ctx.font = `12px ${pal.font}`
  ctx.textBaseline = 'middle'
  const label = t('lab.stage.radius', { value: fmt(sliceRadius(d)) })
  const tw = ctx.measureText(label).width
  const lx = Math.min(rim[0] + 8, w - tw - 10)
  ctx.globalAlpha = 0.92
  ctx.fillStyle = pal.ground
  ctx.fillRect(lx - 4, rim[1] - 10, tw + 8, 20)
  ctx.globalAlpha = 1
  ctx.fillStyle = pal.text
  ctx.fillText(label, lx, rim[1] + 0.5)
}
