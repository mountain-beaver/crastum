// Answers of the tasks, worked out again from the situation of each one (docs/lessons.md).
import type { Checks } from '../types'

/** The slope found by moving the input a hair to both sides. */
const measured = (f: (v: number) => number, at: number) => Math.round(((f(at + 1e-4) - f(at - 1e-4)) / 2e-4) * 1000) / 1000 || 0

const chain = (k: number, c: number, u: number) => measured((v) => (k * v + c) ** 2, u)

/** The loss of this link changes `dy` times as much as y does. */
const weightSlope = (w: number, h: number, dy: number) => measured((v) => dy * v * h, w)

const fork = (k: number, m: number, dy: number) => measured((h) => dy * (k * h + m * h), 1)

/** The first line of a worked way back, 1 to 5, whose product is not the slope nudging finds. */
function firstMistake([x, w1, b, w2, target]: readonly number[], written: readonly number[]): string {
  const loss = (y: number) => (y - target) ** 2
  const a = w1 * x + b
  const h = Math.max(0, a)
  const right = [
    measured(loss, w2 * h),
    measured((v) => loss(v * h), w2),
    measured((v) => loss(w2 * v), h),
    measured((v) => loss(w2 * Math.max(0, v)), a),
    measured((v) => loss(w2 * Math.max(0, v * x + b)), w1),
  ]
  return String(right.findIndex((slope, i) => Math.abs(slope - written[i]) > 0.01) + 1)
}

/** What one step of descent does to w, from two runs beside it. */
function step(x: number, w: number, b: number): string {
  const slope = measured((v) => (Math.max(0, v * x + b) - 5) ** 2, w)
  return slope === 0 ? 'stays' : slope < 0 ? 'grows' : 'shrinks'
}

/** The slope carried back link by link. */
function through(links: number, rate: number, end: number): number {
  let slope = end
  for (let i = 0; i < links; i++) slope *= rate
  return Math.round(slope * 1e6) / 1e6
}

/** One run for the loss as it is and one for each knob moved. */
const runs = (knobs: number) => Array.from({ length: knobs }, () => 1).reduce((s, one) => s + one, 1)

const checks: Checks = {
  'extra-runs': [runs(500), runs(80), runs(2000)],
  chain: [chain(3, 5, 1), chain(4, -3, 2), chain(5, 2, 1)],
  'weight-slope': [weightSlope(0.5, 7, 4), weightSlope(3, -2, 5), weightSlope(-4, 1.5, 6)],
  'wrong-line': [
    firstMistake([3, 2, -1, 4, 17], [6, 30, 24, 24, 48]),
    firstMistake([2, 3, -2, 5, 18], [4, 20, 20, 20, 40]),
    firstMistake([4, 2, -5, 6, 13], [10, 30, 30, 30, 120]),
    firstMistake([5, 2, -8, 3, 2], [8, 16, 24, 48, 240]),
  ],
  fork: [fork(3, -1, 5), fork(-5, 2, 4), fork(2, -6, 3)],
  'closed-bend': [step(2, -3, 1), step(2, 1, 1), step(3, 4, -2), step(-2, -3, 1)],
  'long-chain': [through(6, 0.5, 64), through(4, 3, 2), through(5, 0.1, 300000)],
}

export default checks
