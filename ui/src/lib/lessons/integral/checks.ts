// Answers of the tasks, worked out again from the situation of each one (docs/lessons.md).
import type { Checks } from '../types'

/** Readings taken every `step` minutes, each held until the next one. */
const poured = (flows: readonly number[], step: number) => flows.reduce((sum, flow) => sum + flow * step, 0)

/** Which side of the true distance the strips fall on, from how the speed changes and where it is read. */
function side(speed: 'rising' | 'falling', read: 'start' | 'end'): string {
  const smallestInPiece = (speed === 'rising') === (read === 'start')
  return smallestInPiece ? 'less' : 'more'
}

const lift = (up: number, upTime: number, down: number, downTime: number) => up * upTime - down * downTime

/** A slope taken between two moments very close to each other. */
const speedAt = (area: (t: number) => number, t: number) => Math.round(((area(t + 1e-5) - area(t - 1e-5)) / 2e-5) * 1e4) / 1e4

/** The area by many thin strips: no antiderivative is used to check one. */
function under(f: (x: number) => number, from: number, to: number): number {
  const n = 200_000
  const dx = (to - from) / n
  let sum = 0
  for (let i = 0; i < n; i++) sum += f(from + (i + 0.5) * dx) * dx
  return Math.round(sum * 1e4) / 1e4
}

const checks: Checks = {
  readings: [poured([12, 9, 7, 4], 5), poured([6, 10, 11, 15], 4), poured([20, 14, 8], 10), poured([3, 5, 8, 8], 6)],
  'under-or-over': [side('falling', 'start'), side('rising', 'start'), side('rising', 'end'), side('falling', 'end')],
  lift: [lift(2, 6, 1.5, 4), lift(3, 4, 2, 9), lift(1.5, 8, 2.5, 2), lift(2.5, 4, 1, 7)],
  'area-shape': [null, null, null, null],
  'speed-from-area': [speedAt((t) => t * t + 3 * t, 5), speedAt((t) => 2 * t * t + t, 4), speedAt((t) => t ** 3, 2), speedAt((t) => 10 * t - t * t, 2)],
  'by-antiderivative': [under((x) => 3 * x * x + 2, 2, 4), under((x) => 2 * x + 5, 2, 6), under((x) => 6 * x * x, 1, 2), under((x) => 4 * x ** 3, 1, 3)],
}

export default checks
