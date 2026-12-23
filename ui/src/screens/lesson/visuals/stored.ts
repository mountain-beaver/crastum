// Visuals of a stored reply. The host checked them when the reply came, but the store may have been
// restored from a file, so only the expected shapes are used. SVG text is cleaned again where it is
// drawn (svg.ts).
import type { PlacedVisual, PlotPoint, SceneKind, SceneLens, VisualBlock } from '../../../lib/bridge/chat'

const SCENES: readonly SceneKind[] = ['unit_circle', 'vertex_form', 'line', 'harmonic', 'ohm', 'halving', 'powers_of_two']
const LENSES: readonly SceneLens[] = ['compare', 'top', 'projection', 'wave']
/** The host's caps: visuals in a reply, points of a plot, rows of its table. */
const MAX_VISUALS = 4
const MAX_POINTS = 2000

const finite = (v: unknown): v is number => typeof v === 'number' && Number.isFinite(v)
const numbers = (v: unknown, max: number): v is number[] => Array.isArray(v) && v.length <= max && v.every(finite)
/** Bounds apart by more than rounding: axis ticks cannot be counted between numbers that are nearly equal. */
const range = (v: unknown): v is [number, number] =>
  numbers(v, 2) && v.length === 2 && v[1] - v[0] > Math.max(Math.abs(v[0]), Math.abs(v[1])) * 1e-9 && Number.isFinite(v[1] - v[0])
const points = (v: unknown): v is PlotPoint[] =>
  Array.isArray(v) && v.length <= MAX_POINTS && v.every((p) => Array.isArray(p) && p.length === 2 && finite(p[0]) && (p[1] === null || finite(p[1])))

function asBlock(v: unknown): VisualBlock | null {
  const b = v as Record<string, unknown> | null
  if (!b || typeof b !== 'object') return null
  switch (b.kind) {
    case 'scene_update':
      if (!SCENES.includes(b.scene as SceneKind) || !numbers(b.params, 4) || !b.params.length) return null
      return {
        kind: 'scene_update',
        scene: b.scene as SceneKind,
        params: b.params,
        ...(LENSES.includes(b.lens as SceneLens) ? { lens: b.lens as SceneLens } : {}),
        ...(finite(b.start) ? { start: b.start } : {}),
        ...(finite(b.target) ? { target: b.target } : {}),
        marks: numbers(b.marks, 16) ? b.marks : [],
      }
    case 'function_plot':
      if (typeof b.title !== 'string' || typeof b.expr !== 'string' || !range(b.x) || !range(b.y) || !points(b.points) || !points(b.table)) return null
      return { kind: 'function_plot', title: b.title, expr: b.expr, x: b.x, y: b.y, points: b.points, table: b.table }
    case 'svg':
      return typeof b.title === 'string' && typeof b.svg === 'string' ? { kind: 'svg', title: b.title, svg: b.svg } : null
    default:
      return null
  }
}

/** The usable visuals of a stored attachment, in the order of the text. */
export function asVisuals(v: unknown, text: string): PlacedVisual[] {
  if (!Array.isArray(v)) return []
  const out: PlacedVisual[] = []
  for (const x of v as { at?: unknown; block?: unknown }[]) {
    const block = asBlock(x?.block)
    if (block && finite(x.at)) out.push({ at: Math.min(Math.max(0, Math.trunc(x.at)), text.length), block })
  }
  return out.sort((a, b) => a.at - b.at).slice(0, MAX_VISUALS)
}
