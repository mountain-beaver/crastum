// Answers of the tasks, worked out again from the situation of each one (docs/lessons.md).
import type { Checks } from '../types'

/** One look at each: the time grows as the number of items. */
const scan = (from: number, to: number, time: number) => (time * to) / from

/** Every pair once, counted as pairs. */
const everyPair = (from: number, to: number, time: number) => (time * to * (to - 1)) / (from * (from - 1))

/** The first line of a handshake count that differs from the rule. */
function wrongLine(people: number, hands: number, product: number, handshakes: number, factor: number): string {
  const right = [people - 1, people * (people - 1), (people * (people - 1)) / 2]
  const written = [hands, product, handshakes]
  const at = right.findIndex((v, i) => written[i] !== v)
  // Twice the people give about four times the handshakes.
  return at >= 0 ? String(at + 1) : factor === 4 ? '' : '4'
}

/** Questions of a search by halving in the worst case, counted one by one. */
function questions(n: number): number {
  let asked = 0
  for (let left = n; left > 0; left = Math.floor(left / 2)) asked++
  return asked
}

/** The longest input whose n² steps fit into an hour of a computer `speed` times as fast. */
function longest(before: number, speed: number): number {
  const steps = before * before * speed
  let n = before
  while ((n + 1) * (n + 1) <= steps) n++
  return n
}

/** Moves of merge sort: every round passes the whole list once. */
function moves(n: number): number {
  let total = 0
  for (let run = 1; run < n; run *= 2) total += n
  return total
}

/** The key of the option that shows this number. */
const keyOf = (options: Readonly<Record<string, number>>, value: number) => Object.keys(options).find((k) => options[k] === value) ?? ''

const checks: Checks = {
  'count-scan': [scan(400, 1000, 2), scan(300, 1200, 3), scan(500, 1500, 4), scan(200, 900, 2)],
  'pairs-time': [everyPair(200, 600, 3), everyPair(100, 500, 2), everyPair(400, 1200, 5), everyPair(300, 3000, 1)],
  handshakes: [wrongLine(8, 7, 56, 56, 2), wrongLine(10, 10, 100, 50, 4), wrongLine(6, 5, 30, 15, 2), wrongLine(12, 11, 23, 11.5, 4)],
  'halve-growth': [questions(1_000_000), questions(4000), questions(240_000), questions(16_000)],
  'faster-machine': [longest(10_000, 100), longest(10_000, 4), longest(5000, 9), longest(2000, 25)],
  'merge-steps': [
    keyOf({ a: 20_480, b: 22_528, c: 40_960, d: 11_264 }, moves(2048)),
    keyOf({ a: 32_768, b: 8192, c: 10_240, d: 2560 }, moves(1024)),
    keyOf({ a: 448, b: 1536, c: 768, d: 896 }, moves(128)),
    keyOf({ a: 106_496, b: 196_608, c: 53_248, d: 98_304 }, moves(8192)),
  ],
  'test-misleads': [null, null, null, null],
}

export default checks
