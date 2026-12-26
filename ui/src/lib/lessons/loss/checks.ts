// Answers of the tasks, worked out again from the situation of each one (docs/lessons.md).
import type { Checks } from '../types'

const squares = (p: number, answers: readonly number[]) => answers.reduce((s, a) => s + (a - p) * (a - p), 0)
const lengths = (p: number, answers: readonly number[]) => answers.reduce((s, a) => s + Math.abs(a - p), 0)

/** The best number, found by trying every tenth: no formula to share a mistake with. */
function best(loss: (p: number, answers: readonly number[]) => number, answers: readonly number[]): number {
  let at = 0
  for (let i = 0; i <= 2000; i++) if (loss(i / 10, answers) < loss(at, answers)) at = i / 10
  return at
}

const moved = (answers: readonly number[], to: number) => best(squares, [...answers.slice(0, -1), to]) - best(squares, answers)

/**
 * Of two places with the same height on a sum of squares, the bottom is the one equally far from
 * both. With `several` (three or more) answers the height there cannot be less than three squares of
 * that distance: a smaller one would be a situation that does not exist.
 */
function bottom(a: number, b: number, height: number): number {
  if (height < 3 * ((b - a) / 2) ** 2) return NaN
  let w = a
  while (Math.abs(w - a) < Math.abs(b - w)) w += 1
  return w
}

const checks: Checks = {
  sum: [squares(10, [8, 11, 15]), squares(20, [14, 19, 23]), squares(7, [4, 9, 13])],
  mean: [best(squares, [3, 5, 7, 21]), best(squares, [2, 4, 9, 29]), best(squares, [10, 12, 13, 14, 41])],
  median: [best(lengths, [30, 4, 7, 5, 6]), best(lengths, [50, 9, 2, 8, 11]), best(lengths, [18, 3, 40, 15, 14])],
  shift: [moved([2, 4, 5, 6, 8], 58), moved([1, 3, 4, 5, 7], 37), moved([6, 7, 9, 10, 13], 113)],
  choose: [null, null, null],
  bottom: [bottom(3, 11, 60), bottom(-2, 8, 90), bottom(10, 24, 170)],
}

export default checks
