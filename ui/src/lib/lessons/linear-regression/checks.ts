// Answers of the tasks, worked out again from the situation of each one (docs/lessons.md).
import type { Checks } from '../types'

type Pair = readonly [number, number]

const squares = (k: number, b: number, points: readonly Pair[]) => points.reduce((s, [x, y]) => s + (y - (k * x + b)) ** 2, 0)

/** The first line of a written solution that differs from what the rule gives. */
function wrongLine(k: number, b: number, x: number, y: number, written: readonly [number, number, number, number]): string {
  const predicted = k * x + b
  const missed = y - predicted
  const right = [predicted, missed, missed ** 2, missed ** 2]
  return `l${right.findIndex((v, i) => v !== written[i]) + 1}`
}

/** The value at 0 of the line through two (distance, minutes) places. */
const atZero = ([x1, y1]: Pair, [x2, y2]: Pair) => (x2 * y1 - x1 * y2) / (x2 - x1)

function slope(points: readonly Pair[]): number {
  const n = points.length
  const sum = (f: (p: Pair) => number) => points.reduce((s, p) => s + f(p), 0)
  return (n * sum(([x, y]) => x * y) - sum(([x]) => x) * sum(([, y]) => y)) / (n * sum(([x]) => x * x) - sum(([x]) => x) ** 2)
}

/** Which of the first, the second and the last child turns the line most when 5 cm too high. */
function strongest(ages: readonly number[], asked: readonly [number, number, number]): string {
  const base = ages.map((a): Pair => [a, 100 + 6 * a])
  const turns = asked.map((age) => Math.abs(slope(base.map(([x, y]): Pair => [x, x === age ? y + 5 : y])) - slope(base)))
  return ['first', 'middle', 'last'][turns.indexOf(Math.max(...turns))]
}

const checks: Checks = {
  sum: [
    squares(2, 1, [[1, 4], [2, 3], [3, 10]]),
    squares(3, -1, [[1, 6], [2, 4], [3, 10]]),
    squares(1, 2, [[1, 2], [2, 7], [3, 1]]),
  ],
  slip: [
    wrongLine(4, 6, 5, 23, [26, -3, -9, -9]),
    wrongLine(3, 7, 5, 26, [36, -10, 100, 100]),
    wrongLine(5, 2, 4, 25, [22, 5, 25, 25]),
    wrongLine(2, 9, 6, 17, [21, -4, 16, -4]),
  ],
  meaning: [null, null, null],
  zero: [atZero([6, 30], [10, 42]), atZero([2, 23], [7, 43]), atZero([5, 50], [13, 90])],
  pull: [strongest([2, 3, 4, 5, 11], [2, 5, 11]), strongest([2, 9, 10, 11, 13], [2, 9, 13]), strongest([4, 5, 6, 7, 13], [4, 7, 13])],
  beyond: [null, null, null],
}

export default checks
