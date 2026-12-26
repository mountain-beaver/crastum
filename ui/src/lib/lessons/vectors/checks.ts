// Answers of the tasks, worked out again from the situation of each one (docs/lessons.md).
import type { Checks } from '../types'
import { add, dot, norm, sub, times, type Vec } from './plane'

/** The key of the offered place that is the same step taken from the new start. */
function lands(from: Vec, to: Vec, start: Vec, offered: Readonly<Record<string, Vec>>): string {
  const end = add(start, sub(to, from))
  return Object.keys(offered).find((k) => offered[k][0] === end[0] && offered[k][1] === end[1]) ?? 'none'
}

const force = (a: Vec, b: Vec) => norm(add(a, b))
/** The part of the engine's speed that is left for the way across. */
const across = (engine: number, river: number) => Math.sqrt(engine ** 2 - river ** 2)

/** The number of steps a that leads from the end of b to the target, the same in both coordinates. */
function steps(a: Vec, b: Vec, target: Vec): number {
  const k = (target[0] - b[0]) / a[0]
  return add(b, times(k, a))[1] === target[1] ? k : NaN
}

/**
 * The first line of a perpendicularity check that does not follow: the factors written in line 1,
 * the two products of line 2, their sum in line 3. When all three hold, the conclusion is wrong.
 */
function slip(a: Vec, b: Vec, factors: readonly [Vec, Vec], products: Vec, total: number): string {
  const [first, second] = factors
  if (first[0] !== a[0] || first[1] !== b[0] || second[0] !== a[1] || second[1] !== b[1]) return '1'
  if (products[0] !== first[0] * first[1] || products[1] !== second[0] * second[1]) return '2'
  return total === products[0] + products[1] ? '4' : '3'
}

/** t with known · (t, y) = 0 or known · (x, t) = 0. */
const perpendicularFirst = (known: Vec, second: number) => (-known[1] * second) / known[0]
const perpendicularSecond = (known: Vec, first: number) => (-known[0] * first) / known[1]

/** The film with the highest dot product with the taste. */
const best = (taste: Vec, films: Readonly<Record<string, Vec>>) => Object.keys(films).reduce((a, b) => (dot(taste, films[b]) > dot(taste, films[a]) ? b : a))

const checks: Checks = {
  'same-flight': [
    lands([2, 1], [5, 5], [-1, 3], { moved: [2, 7], same: [5, 5], added: [4, 8], back: [-4, -1] }),
    lands([1, 2], [4, 0], [-2, 5], { moved: [1, 3], same: [4, 0], added: [2, 5], back: [-5, 7] }),
    lands([6, 1], [2, 4], [3, -2], { moved: [-1, 1], same: [2, 4], added: [5, 2], back: [7, -5] }),
  ],
  'two-tugs': [force([7, 1], [-1, 7]), force([9, 4], [-4, 8]), force([12, 2], [-4, 13])],
  'straight-across': [across(13, 5), across(17, 8), across(25, 7)],
  'how-many': [steps([2, -1], [7, 1], [1, 4]), steps([2, 3], [10, 5], [2, -7]), steps([-2, 1], [3, -4], [9, -7])],
  'wrong-line': [
    slip([3, -2], [4, 6], [[3, 4], [-2, 6]], [12, 12], 24),
    slip([2, 5], [10, -4], [[2, -4], [5, 10]], [-8, 50], 42),
    slip([4, 1], [-2, 8], [[4, -2], [1, 8]], [-8, 8], 0),
  ],
  'right-angle': [perpendicularSecond([4, 6], 3), perpendicularFirst([2, 3], 4), perpendicularFirst([8, -4], 6)],
  taste: [
    best([4, -2], { longest: [5, 5], best: [3, -4], alike: [4, -1], one: [0, -5] }),
    best([-2, 4], { alike: [-2, 4], one: [0, 5], best: [-4, 4], longest: [5, 5] }),
    best([5, 1], { one: [5, -4], alike: [5, -1], longest: [3, 3], best: [4, 5] }),
  ],
}

export default checks
