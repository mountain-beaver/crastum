// Answers of the tasks, worked out again from the situation of each one (docs/lessons.md).
import type { Checks } from '../types'

type Pair = readonly [number, number]

const likeness = (a: Pair, b: Pair) => Math.round(((a[0] * b[0] + a[1] * b[1]) / Math.sqrt((a[0] ** 2 + a[1] ** 2) * (b[0] ** 2 + b[1] ** 2))) * 100) / 100

/** The first line of a written solution that differs from the rule. */
function wrongLine(a: Pair, b: Pair, written: readonly [number, number, number, number]): string {
  const top = a[0] * b[0] + a[1] * b[1]
  const first = Math.hypot(...a)
  const second = Math.hypot(...b)
  const right = [top, first, second, top / (first * second)]
  return String(right.findIndex((v, i) => Math.abs(v - written[i]) > 0.005) + 1)
}

/** The key of the place reached from `c` by the step from `a` to `b`. */
function sameStep(a: Pair, b: Pair, c: Pair, options: Readonly<Record<string, Pair>>): string {
  const end = [c[0] + b[0] - a[0], c[1] + b[1] - a[1]]
  return Object.keys(options).filter((k) => options[k][0] === end[0] && options[k][1] === end[1]).join()
}

const checks: Checks = {
  'why-near': [null, null, null],
  'new-word': [null, null, null, null],
  cosine: [likeness([3, 4], [4, 3]), likeness([1, 2], [2, 1]), likeness([4, 3], [8, 6]), likeness([5, 0], [3, 4])],
  'wrong-line': [
    wrongLine([3, 4], [8, 6], [48, 7, 10, 48 / 70]),
    wrongLine([6, 8], [4, 3], [48, 10, 5, 48 / 15]),
    wrongLine([1, 0], [3, 4], [8, 1, 5, 8 / 5]),
    wrongLine([5, 12], [3, 4], [63, 13, 7, 63 / 91]),
  ],
  // All the counts of one word grow by the same factor: its arrow gets longer and does not turn.
  'ten-times': [null, null, null],
  'same-step': [
    sameStep([2, 1], [3, 4], [6, 2], { a: [5, -1], b: [7, 5], c: [9, 6], d: [8, 4] }),
    sameStep([1, 5], [4, 6], [2, 1], { a: [5, 2], b: [-1, 0], c: [6, 7], d: [3, 4] }),
    sameStep([7, 2], [6, 5], [3, 3], { a: [4, 0], b: [9, 8], c: [2, 6], d: [4, 6] }),
    sameStep([5, 5], [8, 3], [1, 6], { a: [-2, 8], b: [4, 8], c: [9, 9], d: [4, 4] }),
  ],
  'which-texts': [null, null, null, null],
}

export default checks
