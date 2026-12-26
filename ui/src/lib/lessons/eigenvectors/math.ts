// The moves of the lesson on eigenvectors and what can be asked of them. Pure.
import { apply, compose, dot, IDENTITY, norm, times, type Matrix, type Vec } from '../vectors/plane'

/** The move that is repeated: it keeps the lines at 45 and 135 degrees, by 3 and by 1. */
export const REPEATED: Matrix = { i: [2, 1], j: [1, 2] }
/** The move where the lines are looked for: 45 degrees by 3, 90 degrees by 2. Not at a right angle. */
export const SEARCHED: Matrix = { i: [3, 1], j: [0, 2] }
export const SEARCHED_LINES = [45, 90] as const
export const ROOTS = [1, 3] as const
/** The line almost every start turns to, and the one that stays where it is. */
export const STRONG = 45
export const WEAK = 135
/** The arrow after a move, as it is written in any language. */
export const IMAGE = 'Av'
export const TWELVE: readonly number[] = Array.from({ length: 12 }, (_, n) => 15 + 30 * n)

const tidy = (v: number) => (Math.abs(v) < 1e-9 ? 0 : v)
export const towards = (degrees: number, length = 1): Vec => [length * Math.cos((degrees * Math.PI) / 180), length * Math.sin((degrees * Math.PI) / 180)]

/** The angle from `a` to `b`, in degrees between -180 and 180. */
export function turnBetween(a: Vec, b: Vec): number {
  const cross = tidy(a[0] * b[1] - a[1] * b[0])
  const along = a[0] * b[0] + a[1] * b[1]
  return (Math.atan2(cross, along) * 180) / Math.PI
}

/** The stretch of an arrow that keeps its line, negative when it is turned back; null otherwise. */
export function stretchOf(m: Matrix, v: Vec): number | null {
  const image = apply(m, v)
  if (Math.abs(v[0] * image[1] - v[1] * image[0]) > 1e-6 * dot(v, v)) return null
  return dot(v, image) / dot(v, v)
}

export const shifted = (m: Matrix, lambda: number): Matrix => ({ i: [m.i[0] - lambda, m.i[1]], j: [m.j[0], m.j[1] - lambda] })
export const power = (m: Matrix, n: number): Matrix => Array.from({ length: n }).reduce<Matrix>((out) => compose(m, out), IDENTITY)
export const rotation = (degrees: number): Matrix => ({ i: towards(degrees), j: towards(degrees + 90) })

/** The direction after `n` moves, `n` between whole numbers included, as an arrow of one length. */
export function direction(start: number, n: number, length = 1): Vec {
  const whole = Math.floor(n + 1e-9)
  const from = apply(power(REPEATED, whole), towards(start))
  const to = apply(REPEATED, from)
  const u = Math.max(0, n - whole)
  const at: Vec = [from[0] + (to[0] - from[0]) * u, from[1] + (to[1] - from[1]) * u]
  return times(length / norm(at), at)
}
