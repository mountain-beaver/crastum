// Pure geometry of FunctionPlotCard: only the points atlas-core computed exist here.
// Nothing in this file evaluates a formula or invents samples.
import type { PlotPoint } from '../../../lib/bridge/chat'

/** A point with a value on the curve (no nulls). */
export type SegmentPoint = [x: number, y: number]

/** Cleans binary float noise and negative zero (`-0` and `0.30000000000000004`). */
function roundTo(value: number, decimals: number): number {
  const d = Math.max(0, Math.min(100, decimals))
  const r = d <= 100 ? Number(value.toFixed(d)) : Number(value.toPrecision(12))
  return r === 0 ? 0 : r
}

/** Decimal places needed to write a step of 1, 2 or 5 times a power of ten exactly. */
function stepDecimals(step: number): number {
  if (!Number.isFinite(step) || step === 0) return 0
  // 1e-12 absorbs log10 noise at exact powers of ten, so 0.001 gives 3 rather than 2.
  const d = -Math.floor(Math.log10(Math.abs(step)) + 1e-12)
  return Math.max(0, Math.min(100, d))
}

/**
 * Tick values inside [min, max] with a step of 1, 2 or 5 times a power of ten,
 * about as many ticks as `about`. Values are cleaned so no tick is -0 or float noise.
 */
export function niceTicks(min: number, max: number, about: number): number[] {
  if (!Number.isFinite(min) || !Number.isFinite(max)) return []
  let lo = min
  let hi = max
  if (lo > hi) [lo, hi] = [hi, lo]
  if (lo === hi) return [lo === 0 ? 0 : lo]

  const target = Math.max(1, Number.isFinite(about) ? about : 1)
  const raw = (hi - lo) / target
  const exp = Math.floor(Math.log10(raw))
  const base = 10 ** exp
  // 1, 2, 5, 10 times the decade: pick the one whose tick count is closest to `about`.
  let step = base
  let best = Number.POSITIVE_INFINITY
  for (const m of [1, 2, 5, 10]) {
    const candidate = m * base
    const distance = Math.abs((hi - lo) / candidate - target)
    if (distance < best - 1e-12) {
      best = distance
      step = candidate
    }
  }
  const decimals = stepDecimals(step)
  // The epsilon keeps exact endpoints in the list despite float division.
  const first = Math.ceil(lo / step - 1e-9)
  const last = Math.floor(hi / step + 1e-9)
  const out: number[] = []
  // Above 2^53 `i++` changes nothing.
  if (Math.abs(first) > Number.MAX_SAFE_INTEGER || Math.abs(last) > Number.MAX_SAFE_INTEGER) return out
  for (let i = first; i <= last; i++) {
    const v = roundTo(i * step, decimals)
    if (out.length > 0 && v === out[out.length - 1]) continue
    out.push(v)
  }
  return out
}

/**
 * Splits points into continuous drawable runs: nulls break the curve, and leaving the
 * y range breaks it too so a pole never draws a vertical line across the gap.
 * Each run keeps one point beyond the edge so the curve reaches the plot border
 * (the SVG clips the overshoot).
 */
export function segments(points: PlotPoint[], y: [number, number]): SegmentPoint[][] {
  const lo = Math.min(y[0], y[1])
  const hi = Math.max(y[0], y[1])
  const out: SegmentPoint[][] = []
  let current: SegmentPoint[] = []
  // Last out-of-range point: it closes the previous run and starts the next one.
  let beyond: SegmentPoint | null = null

  const flush = () => {
    if (current.length >= 2) out.push(current)
    current = []
  }

  for (const [x, v] of points) {
    if (v === null || !Number.isFinite(v) || !Number.isFinite(x)) {
      flush()
      beyond = null
      continue
    }
    if (v < lo || v > hi) {
      if (current.length > 0) {
        current.push([x, v])
        flush()
      }
      beyond = [x, v]
    } else {
      if (current.length === 0 && beyond) current.push(beyond)
      current.push([x, v])
      beyond = null
    }
  }
  flush()
  return out
}

function coord(v: number): string {
  const r = Math.round(v * 100) / 100
  return (r === 0 ? 0 : r).toString()
}

/** SVG path data of one run of points under the scale functions. */
export function path(segment: SegmentPoint[], sx: (x: number) => number, sy: (y: number) => number): string {
  let d = ''
  for (let i = 0; i < segment.length; i++) {
    const [x, y] = segment[i]
    d += `${i === 0 ? 'M' : 'L'}${coord(sx(x))} ${coord(sy(y))}`
  }
  return d
}

/** Index of the point whose x is closest to `x` (null-valued points count). -1 for no points. */
export function nearest(points: PlotPoint[], x: number): number {
  if (points.length === 0) return -1
  let best = 0
  let bestDistance = Math.abs(points[0][0] - x)
  for (let i = 1; i < points.length; i++) {
    const d = Math.abs(points[i][0] - x)
    if (d < bestDistance) {
      best = i
      bestDistance = d
    }
  }
  return best
}
