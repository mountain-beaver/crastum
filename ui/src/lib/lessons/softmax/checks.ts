// Answers of the tasks, worked out again from the situation of each one (docs/lessons.md).
import type { Checks } from '../types'

/** Shares of the scores at a temperature. */
function shares(scores: readonly number[], temperature = 1): number[] {
  const powers = scores.map((s) => Math.exp(s / temperature))
  const sum = powers.reduce((a, b) => a + b, 0)
  return powers.map((p) => p / sum)
}

const firstPercent = (a: number, b: number) => Math.round(shares([a, b])[0] * 100)
const ratio = (a: number, b: number) => {
  const [p, q] = shares([a, b, 1, 1])
  return Math.round((p / q) * 10) / 10
}

/** The first line of a written solution that differs from the rule, on rounded values. */
function wrongLine(a: number, b: number, written: readonly [number, number, number, number]): string {
  const up = Math.exp(a)
  const down = Math.exp(b)
  const right = [up, down, up + down, up / (up + down)]
  return String(right.findIndex((v, i) => Math.abs(v - written[i]) > 0.02) + 1)
}

/** The key of the change that leaves every share where it was. */
function unmoved(scores: readonly number[], changes: Readonly<Record<string, (s: readonly number[]) => number[]>>): string {
  const before = shares(scores)
  return Object.keys(changes).filter((key) => shares(changes[key](scores)).every((p, i) => Math.abs(p - before[i]) < 1e-9)).join()
}

const all = (f: (x: number) => number) => (s: readonly number[]) => s.map(f)
const only = (which: (s: readonly number[]) => number, f: (x: number) => number) => (s: readonly number[]) => s.map((x) => (x === which(s) ? f(x) : x))
const largest = (s: readonly number[]) => Math.max(...s)
const smallest = (s: readonly number[]) => Math.min(...s)

/** The temperature at which a gap of `gap` points acts as a gap of `wanted`, found by halving. */
function temperatureFor(gap: number, wanted: number): number {
  let low = 0.01
  let high = 100
  for (let i = 0; i < 80; i++) {
    const middle = (low + high) / 2
    const [p, q] = shares([gap, 0], middle)
    if (Math.log(p / q) > wanted) low = middle
    else high = middle
  }
  return Math.round(low * 1000) / 1000
}

const checks: Checks = {
  'two-words': [firstPercent(6, 5), firstPercent(5, 3), firstPercent(2, -1), firstPercent(8, 4)],
  // e^x is written with two decimals; the first line that is off is the wrong one.
  'wrong-line': [
    wrongLine(2, 0, [7.39, 0, 7.39, 1]),
    wrongLine(1, -1, [2.72, -2.72, 0, 0]),
    wrongLine(3, 1, [20.09, 2.72, 4, 5]),
    wrongLine(2, 1, [7.39, 2.72, 10.11, 0.27]),
  ],
  ratio: [ratio(8, 5), ratio(2, 0), ratio(-1, -5), ratio(12, 7)],
  shift: [
    unmoved([4, 1, -2], { a: all((x) => x + 7), b: all((x) => x * 7), c: only(largest, (x) => x + 7), d: only(smallest, () => 0) }),
    unmoved([9, 6, 5], { a: all((x) => x / 5), b: only(smallest, (x) => x - 5), c: all((x) => x - 5), d: all((x) => x * 2) }),
    unmoved([0, -3, -5], { a: all((x) => -x), b: all((x) => x + 5), c: all((x) => x * 2), d: all(() => 0) }),
    unmoved([10, 20, 30], { a: all((x) => x / 10), b: only(largest, (x) => x - 20), c: all((x) => x / 2), d: all((x) => x - 20) }),
  ],
  'find-t': [temperatureFor(6, 2), temperatureFor(4, 8), temperatureFor(10, 2), temperatureFor(3, 12)],
  game: [null, null, null],
  sure: [null, null, null, null],
}

export default checks
