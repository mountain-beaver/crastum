// Answers of the tasks, worked out again from the situation of each one (docs/lessons.md).
import type { Checks } from '../types'

const expected = (found: number, tried: number, more: number) => (found / tried) * more
const shareAfterStart = (heads: number, first: number, later: number) => (heads + later / 2) / (first + later)
const bothIndependent = (p: number, q: number) => p * q
const atLeastOne = (p: number, n: number) => 1 - (1 - p) ** n

/** How many of the 36 ordered pairs of two dice fit. */
function pairsWhere(fits: (a: number, b: number) => boolean): number {
  let count = 0
  for (let a = 1; a <= 6; a++) for (let b = 1; b <= 6; b++) if (fits(a, b)) count++
  return count
}

const checks: Checks = {
  estimate: [expected(14, 400, 10000), expected(7, 200, 5000), expected(68, 80, 500), expected(310, 500, 2000)],
  payback: [null, null, null, null],
  diluted: [shareAfterStart(9, 10, 990), shareAfterStart(8, 10, 190), shareAfterStart(18, 20, 980), shareAfterStart(30, 40, 360)],
  pairs: [
    pairsWhere((a, b) => Math.abs(a - b) === 1),
    pairsWhere((a, b) => a * b === 12),
    pairsWhere((a, b) => Math.max(a, b) === 4),
    pairsWhere((a, b) => Math.abs(a - b) === 2),
  ],
  both: [bothIndependent(0.2, 0.1), bothIndependent(0.5, 0.3), bothIndependent(0.4, 0.2), bothIndependent(0.6, 0.7)],
  independent: [null, null, null, null],
  'at-least': [atLeastOne(0.9, 3), atLeastOne(0.2, 3), atLeastOne(0.3, 2), atLeastOne(0.6, 4)],
}

export default checks
