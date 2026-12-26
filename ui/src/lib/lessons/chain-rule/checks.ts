// Answers of the tasks, worked out again from the situation of each one (docs/lessons.md).
import type { Checks } from '../types'

/** Degrees per second: the climb in metres per second and the cooling per metre. */
const felt = (climb: number, cooling: number) => climb * -cooling
/** The derivative of (kx + m)^n, link by link. */
const power = (k: number, m: number, n: number) => (x: number) => n * (k * x + m) ** (n - 1) * k
/** y = g(f(x)) at a point, from the slopes read off: g is asked for at f(x), not at x. */
const chained = (x: number, f: number, fSlope: number, gSlopes: Readonly<Record<number, number>>) => (x in gSlopes && f in gSlopes ? gSlopes[f] * fSlope : NaN)
const bike = (pedals: number, gear: number, wheel: number) => pedals * gear * wheel
const through = (layers: number, factor: number, change: number) => Array.from({ length: layers }).reduce<number>((c) => c * factor, change)

const checks: Checks = {
  'two-rates': [felt(5, 0.006), felt(4, 0.007), felt(20, 0.0065), felt(-3, 0.006)],
  'square-inside': [power(5, 2, 2), power(4, -1, 2), power(2, 7, 3), power(-3, 7, 2)],
  'right-place': [
    chained(2, 5, 3, { 2: 7, 5: 4 }),
    chained(1, 3, 2, { 1: 8, 3: 5 }),
    chained(4, 1, -2, { 4: 6, 1: 3 }),
    chained(3, 6, 0.5, { 3: 9, 6: 8 }),
  ],
  'find-slip': [null, null, null, null],
  'gear-train': [bike(1.5, 3, 2.1), bike(1.2, 2.5, 2.2), bike(2, 3, 2), bike(0.5, 4, 2.3)],
  shrinking: [through(4, 0.5, 0.08), through(3, 2, 0.05), through(4, 0.1, 300), through(3, 1.5, 8)],
}

export default checks
