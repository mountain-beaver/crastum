// Visuals of a stored reply. The host checked them when the reply came, but the store may have been
// restored from a file, so only the expected shapes are used. SVG text is cleaned again where it is
// drawn (svg.ts).
import type { PlacedVisual, PlotPoint, Redraw, RedrawReason, SceneKind, SceneLens, VisualBlock } from '../../../lib/bridge/chat'
import { asLink } from '../../../lib/ui/meaning'

const SCENES: readonly SceneKind[] = ['unit_circle', 'vertex_form', 'line', 'harmonic', 'ohm', 'halving', 'powers_of_two']
const LENSES: readonly SceneLens[] = ['compare', 'top', 'projection', 'wave']
const REASONS: readonly RedrawReason[] = ['wrong', 'mistake', 'hard_to_read', 'missing']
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
      return {
        kind: 'function_plot',
        title: b.title,
        expr: b.expr,
        x: b.x,
        y: b.y,
        points: b.points,
        table: b.table,
        ...(asLink(b.link) ? { link: asLink(b.link) } : {}),
      }
    case 'svg':
      return typeof b.title === 'string' && typeof b.svg === 'string' ? { kind: 'svg', title: b.title, svg: b.svg } : null
    case 'failed':
      return { kind: 'failed' }
    default:
      return null
  }
}

function asRedraw(v: unknown): Redraw | undefined {
  const r = v as Record<string, unknown> | null
  if (!r || typeof r !== 'object' || Array.isArray(r)) return undefined
  if (!REASONS.includes(r.reason as RedrawReason)) return undefined
  const block = asBlock(r.block)
  if (!block || (block.kind !== 'svg' && block.kind !== 'function_plot')) return undefined
  return { block, reason: r.reason as RedrawReason }
}

/** The usable visuals of a stored attachment, in the order of the text. */
export function asVisuals(v: unknown, text: string, redraws?: unknown): PlacedVisual[] {
  if (!Array.isArray(v)) return []
  const map = redraws && typeof redraws === 'object' && !Array.isArray(redraws) ? (redraws as Record<string, unknown>) : null
  const out: PlacedVisual[] = []
  for (let i = 0; i < v.length; i++) {
    const x = v[i] as { at?: unknown; block?: unknown } | null | undefined
    const block = asBlock(x?.block)
    if (!block || !finite(x?.at)) continue
    const key = String(i)
    const redraw = block.kind !== 'scene_update' && map && Object.prototype.hasOwnProperty.call(map, key) ? asRedraw(map[key]) : undefined
    out.push({
      at: Math.min(Math.max(0, Math.trunc(x.at)), text.length),
      block,
      index: i,
      ...(redraw ? { redraw } : {}),
    })
  }
  // The host keeps up to four drawings and, apart from them, up to four notes about lost ones.
  const left = { drawn: MAX_VISUALS, failed: MAX_VISUALS }
  return out.sort((a, b) => a.at - b.at).filter((v) => left[v.block.kind === 'failed' ? 'failed' : 'drawn']-- > 0)
}
