// Answers of the tasks, worked out again from the situation of each one (docs/lessons.md).
import type { Checks } from '../types'
import { apply, det, type Matrix, type Vec } from '../vectors/plane'
import { stretchOf } from './math'

const rows = (top: Vec, bottom: Vec): Matrix => ({ i: [top[0], bottom[0]], j: [top[1], bottom[1]] })

/** The key of the only offered arrow that fits. */
function pick<T>(offered: Readonly<Record<string, T>>, fits: (value: T) => boolean): string {
  const found = Object.keys(offered).filter((k) => fits(offered[k]))
  return found.length === 1 ? found[0] : 'none'
}

const eigenOf = (m: Matrix, offered: Readonly<Record<string, Vec>>) => pick(offered, (v) => stretchOf(m, v) !== null)
const eigenFor = (m: Matrix, value: number, offered: Readonly<Record<string, Vec>>) => pick(offered, (v) => stretchOf(m, v) === value)

/** How many times the image is longer, checked on both coordinates. */
const factor = (v: Vec, image: Vec) => (image[0] / v[0] === image[1] / v[1] ? image[0] / v[0] : NaN)

/** The larger root of λ² − (a + d) λ + det = 0. */
function larger(m: Matrix): number {
  const trace = m.i[0] + m.j[1]
  return (trace + Math.sqrt(trace ** 2 - 4 * det(m))) / 2
}

/** The length after the move was applied again and again, one move at a time. */
function grown(value: number, length: number, times: number): number {
  let out = length
  for (let n = 0; n < times; n++) out *= Math.abs(value)
  return out
}

/** The share of town A, in percent, after very many years. */
function settled(toB: number, toA: number): number {
  let share: Vec = [100, 0]
  const year: Matrix = { i: [1 - toB, toB], j: [toA, 1 - toA] }
  for (let n = 0; n < 500; n++) share = apply(year, share)
  return Math.round(share[0] * 1e6) / 1e6
}

/** A move keeps no line when the roots of its equation are not real. */
const lineless = (m: Matrix) => (m.i[0] + m.j[1]) ** 2 - 4 * det(m) < 0

const checks: Checks = {
  spot: [
    eigenOf(rows([4, 2], [1, 3]), { right: [2, 1], column: [4, 1], axis: [1, 0], even: [1, 1] }),
    eigenOf(rows([2, 3], [1, 4]), { right: [1, 1], column: [2, 3], axis: [1, 0], even: [1, 3] }),
    eigenOf(rows([5, 1], [2, 4]), { right: [1, -2], column: [5, 2], axis: [0, 1], even: [1, 2] }),
  ],
  factor: [factor([3, -2], [-6, 4]), factor([4, -6], [-2, 3]), factor([2, 1], [8, 4])],
  larger: [larger(rows([4, 1], [2, 3])), larger(rows([1, 2], [3, 2])), larger(rows([5, 2], [2, 2]))],
  'arrow-for': [
    eigenFor(rows([3, 1], [2, 2]), 4, { right: [1, 1], signs: [1, -1], column: [3, 2], other: [1, -2] }),
    eigenFor(rows([4, 2], [1, 3]), 2, { right: [1, -1], signs: [1, 1], column: [4, 1], other: [2, 1] }),
    eigenFor(rows([1, 2], [4, 3]), 5, { right: [1, 2], signs: [1, -2], column: [2, 1], other: [1, -1] }),
  ],
  grow: [grown(3, 2, 4), grown(2, 5, 6), grown(-2, 3, 5)],
  'two-towns': [settled(0.3, 0.1), settled(0.2, 0.3), settled(0.1, 0.4)],
  'no-line': [pick({ ones: rows([1, 1], [1, 1]), minus: rows([1, -1], [-1, 1]), shear: rows([1, 1], [0, 1]), right: rows([1, -1], [1, 1]) }, lineless), pick({ sym: rows([2, 1], [1, 2]), right: rows([2, -3], [3, 2]), same: rows([3, 0], [0, 3]), shear: rows([1, 0], [2, 1]) }, lineless), pick({ far: rows([1, 2], [2, 1]), swap: rows([0, 1], [1, 0]), stair: rows([2, 0], [5, 3]), right: rows([1, -2], [2, 1]) }, lineless)],
}

export default checks
