// One neuron on a plane: the weighted sum of two inputs, the step that bends it, and the geometry of
// the places where it answers 1. Pure; the numbers of the tasks are apart (checks.ts).
import type { Vec } from '../vectors/plane'

export type { Vec } from '../vectors/plane'

/** Two weights and the bias: the sum is w1·x1 + w2·x2 + b. */
export type Neuron = readonly [w1: number, w2: number, b: number]

export const sumOf = ([w1, w2, b]: Neuron, [x, y]: Vec): number => w1 * x + w2 * y + b
/** The bend of this lesson is a step: 1 above zero, 0 otherwise. */
export const fire = (s: number): 0 | 1 => (s > 1e-9 ? 1 : 0)
export const answer = (n: Neuron, p: Vec): 0 | 1 => fire(sumOf(n, p))

/** Points that must get 1 and points that must get 0. */
export interface Kinds {
  yes: readonly Vec[]
  no: readonly Vec[]
}

/** Corners crosswise: the exclusive-or arrangement no straight line can split. */
export const CROSS: Kinds = { yes: [[-2, 2], [2, -2]], no: [[2, 2], [-2, -2]] }
/** Two groups a line splits, but not a line through the centre. */
export const CLOUD: Kinds = {
  yes: [[2, 1.5], [1.5, 2], [3, 0.5], [0.5, 3]],
  no: [[1, 0], [0, 1], [-1, -1], [-2, 1.5], [1.5, -2]],
}

/** The neuron of the first section: its numbers are written in the text. */
export const FIRST: Neuron = [2, 1, -1]
/** The two neurons whose sums the third one takes while the bend is being discussed. */
export const PART_A: Neuron = [1, 1, -1]
export const PART_B: Neuron = [1, -1, 1]

/** How many of the points get the answer they should. */
export function onSide(kinds: Kinds, say: (p: Vec) => 0 | 1): number {
  return kinds.yes.filter((p) => say(p) === 1).length + kinds.no.filter((p) => say(p) === 0).length
}

export const total = (kinds: Kinds): number => kinds.yes.length + kinds.no.length

/** Without a bend a neuron over the sums of two neurons is itself one neuron: this one. */
export function collapse(a: Neuron, b: Neuron, [va, vb, c]: Neuron): Neuron {
  return [va * a[0] + vb * b[0], va * a[1] + vb * b[1], va * a[2] + vb * b[2] + c]
}

/** The third neuron after the two others, with the bend: it sees only their 0 and 1. */
export const layered = (a: Neuron, b: Neuron, third: Neuron) => (p: Vec): 0 | 1 => answer(third, [answer(a, p), answer(b, p)])

/** The line x1 + x2 = t as a neuron that answers 1 above it. */
export const slanted = (t: number): Neuron => [1, 1, -t]

// ------------------------------------------------------------------ geometry

export const rect = (x: readonly [number, number], y: readonly [number, number]): Vec[] => [
  [x[0], y[0]],
  [x[1], y[0]],
  [x[1], y[1]],
  [x[0], y[1]],
]

/** The part of a convex polygon where the linear function f is above zero. */
export function clip(polygon: readonly Vec[], f: (p: Vec) => number): Vec[] {
  const out: Vec[] = []
  for (let i = 0; i < polygon.length; i++) {
    const p = polygon[i]
    const q = polygon[(i + 1) % polygon.length]
    const fp = f(p)
    const fq = f(q)
    if (fp > 0) out.push(p)
    if (fp > 0 !== fq > 0) {
      const u = fp / (fp - fq)
      out.push([p[0] + u * (q[0] - p[0]), p[1] + u * (q[1] - p[1])])
    }
  }
  return out
}

/** The piece of the line `sum = 0` inside a window, or null when it does not cross it. */
export function zeroLine(n: Neuron, x: readonly [number, number], y: readonly [number, number]): [Vec, Vec] | null {
  if (!n[0] && !n[1]) return null
  const corners = rect(x, y)
  const hits: Vec[] = []
  for (let i = 0; i < 4; i++) {
    const p = corners[i]
    const q = corners[(i + 1) % 4]
    const fp = sumOf(n, p)
    const fq = sumOf(n, q)
    if (fp === 0 && fq === 0) return [p, q]
    if (fp * fq > 0) continue
    const u = fp / (fp - fq)
    const hit: Vec = [p[0] + u * (q[0] - p[0]), p[1] + u * (q[1] - p[1])]
    if (!hits.some((h) => Math.hypot(h[0] - hit[0], h[1] - hit[1]) < 1e-6)) hits.push(hit)
  }
  return hits.length >= 2 ? [hits[0], hits[1]] : null
}

/** The pieces of a window where the network of three answers 1, as polygons. */
export function lit(a: Neuron, b: Neuron, third: Neuron, window: readonly Vec[]): Vec[][] {
  const pieces: Vec[][] = []
  for (const ha of [0, 1] as const) {
    for (const hb of [0, 1] as const) {
      if (!answer(third, [ha, hb])) continue
      const half = clip(window, (p) => (ha ? 1 : -1) * sumOf(a, p))
      const piece = clip(half, (p) => (hb ? 1 : -1) * sumOf(b, p))
      if (piece.length > 2) pieces.push(piece)
    }
  }
  return pieces
}

/** The border of that network: the pieces of the two lines with 1 on one side and 0 on the other. */
export function borders(a: Neuron, b: Neuron, third: Neuron, x: readonly [number, number], y: readonly [number, number]): [Vec, Vec][] {
  const say = layered(a, b, third)
  const out: [Vec, Vec][] = []
  for (const [line, other] of [[a, b], [b, a]] as const) {
    const segment = zeroLine(line, x, y)
    if (!segment) continue
    const [p, q] = segment
    const fp = sumOf(other, p)
    const fq = sumOf(other, q)
    const at = (u: number): Vec => [p[0] + u * (q[0] - p[0]), p[1] + u * (q[1] - p[1])]
    const cuts = fp * fq < 0 ? [0, fp / (fp - fq), 1] : [0, 1]
    for (let i = 1; i < cuts.length; i++) {
      const [mx, my] = at((cuts[i - 1] + cuts[i]) / 2)
      const length = Math.hypot(line[0], line[1])
      const [nx, ny] = [(line[0] / length) * 1e-4, (line[1] / length) * 1e-4]
      if (say([mx + nx, my + ny]) !== say([mx - nx, my - ny])) out.push([at(cuts[i - 1]), at(cuts[i])])
    }
  }
  return out
}
