// Answers of the tasks, worked out again from the situation of each one (docs/lessons.md).
import type { Checks } from '../types'

const metres = (t: number) => t * t
const averageSpeed = (from: number, to: number) => (metres(to) - metres(from)) / (to - from)
const quotient = (f: (x: number) => number, at: number) => (h: number) => (f(at + h) - f(at)) / h

const checks: Checks = {
  average: [averageSpeed(1, 4), averageSpeed(2, 5), averageSpeed(3, 5), averageSpeed(1, 3)],
  simplify: [quotient((x) => x * x, 3), quotient((x) => x * x, 5), quotient((x) => 2 * x * x, 1), quotient((x) => x * x + 7, 4)],
  'zero-over-zero': [null, null, null],
  'slope-graph': [null, null, null],
  nearby: [80 - (12 * 10) / 60, 70 - (3 * 20) / 60, 200 + (30 * 10) / 60, 9000 - (600 * 15) / 60],
  corner: [null, null, null],
}

export default checks
