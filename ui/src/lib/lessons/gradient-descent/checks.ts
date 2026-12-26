// Answers of the tasks, worked out again from the situation of each one (docs/lessons.md).
import type { Checks } from '../types'

const step = (w: number, slope: number, eta: number) => w - eta * slope

/** What w does under slope 4w, watched for twenty steps. */
function behaviour(eta: number): string {
  const path = [1]
  for (let i = 0; i < 20; i++) path.push(step(path[i], 4 * path[i], eta))
  if (Math.abs(path[1]) < 1e-9) return 'land'
  if (path[1] > 0) return 'creep'
  return Math.abs(path[20]) < 1 ? 'bounce' : 'escape'
}

/** The first line of the two-knob solution that differs from the rule. */
function wrongLine(a: number, b: number, sa: number, sb: number, written: readonly [number, number, number, number]): string {
  const right = [0.5 * sa, step(a, sa, 0.5), 0.5 * sb, step(b, sb, 0.5)]
  return String(right.findIndex((v, i) => Math.abs(v - written[i]) > 1e-9) + 1)
}

/** Steps of equal length it takes to walk a distance, counted one by one. */
function walk(slope: number, eta: number, distance: number): number {
  let n = 0
  for (let left = distance; left > 1e-7; left -= eta * slope) n++
  return n
}

const checks: Checks = {
  'one-step': [step(2, -3, 0.1), step(5, 4, 0.2), step(-1, -6, 0.5), step(-2, 5, 0.1)],
  'step-size': [behaviour(0.4), behaviour(0.1), behaviour(0.6), behaviour(0.25)],
  'one-jump': [3 / (5 * 3), 6 / (4 * 6), 2 / (10 * 2), 2 / (8 * 2)],
  'two-knobs': [wrongLine(4, 1, 2, -6, [1, 3, -3, -2]), wrongLine(3, 2, 4, -2, [2, 1, 2, 0]), wrongLine(6, 5, 2, 4, [1, 7, 2, 3]), wrongLine(5, 3, 6, 2, [5.5, -0.5, 1, 2])],
  stuck: [null, null, null],
  plateau: [walk(0.002, 0.5, 3), walk(0.001, 0.1, 5), walk(0.01, 0.2, 4), walk(0.004, 0.5, 1)],
}

export default checks
