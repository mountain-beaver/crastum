// Answers of the tasks, worked out again from the situation of each one (docs/lessons.md).
import type { Checks } from '../types'

const weighted = (w1: number, w2: number, b: number, x1: number, x2: number) => w1 * x1 + w2 * x2 + b

/** The key of the only pair of inputs, a to d, with a sum above zero. */
function which(w1: number, w2: number, b: number, pairs: readonly [number, number][]): string {
  const firing = pairs.map(([x1, x2], i) => (weighted(w1, w2, b, x1, x2) > 0 ? 'abcd'[i] : '')).filter(Boolean)
  return firing.join('+')
}

/** The bias that makes the sum cross zero exactly where `w1·x1 + w2·x2` crosses the threshold. */
function bias(w1: number, w2: number, threshold: number): number {
  const onThreshold = [threshold / w1, 0] as const
  return 0 - (w1 * onThreshold[0] + w2 * onThreshold[1])
}

/** Every answer of a neuron, its three numbers multiplied by k, compared with the answers before. */
function scaled(k: number): string {
  const sums = [-3, -1, 2, 5]
  if (sums.every((s) => s > 0 === k * s > 0)) return 'same'
  return sums.every((s) => s > 0 !== k * s > 0) ? 'swap' : 'turn'
}

type Rule = (x1: number, x2: number) => boolean

/** Whether some weights and bias, tried over a grid, give the rule on all four pairs of 0 and 1. */
function oneNeuron(rule: Rule): boolean {
  const grid = [-2, -1.5, -1, -0.5, 0, 0.5, 1, 1.5, 2]
  const pairs = [[0, 0], [0, 1], [1, 0], [1, 1]] as const
  return grid.some((w1) => grid.some((w2) => grid.some((b) => pairs.every(([x1, x2]) => weighted(w1, w2, b, x1, x2) > 0 === rule(x1, x2)))))
}

const beyond = (rules: Readonly<Record<string, Rule>>) =>
  Object.entries(rules)
    .filter(([, rule]) => !oneNeuron(rule))
    .map(([key]) => key)
    .join('+')

/** Where the third neuron answers 1: tried below, between and above the two thresholds. */
function comfort(third: (a: number, b: number) => number): string {
  const [below, between, above] = [third(0, 0), third(1, 0), third(1, 1)].map((s) => (s > 0 ? 1 : 0))
  const by: Readonly<Record<string, string>> = { '010': 'between', '101': 'outside', '011': 'low', '001': 'high' }
  return by[`${below}${between}${above}`]
}

/** Weight and bias of `k·A − B + c` as one neuron, applied to x. */
const layers = (a: (x: number) => number, b: (x: number) => number, k: number, c: number) => (x: number) => k * a(x) - b(x) + c

const checks: Checks = {
  'weighted-sum': [weighted(3, -2, 1, 4, 5), weighted(-2, 4, -3, 3, 2), weighted(5, -3, 2, 3, 4)],
  'which-input': [
    which(1, -2, -3, [[4, 1], [3, -1], [-2, 1], [1, 2]]),
    which(-1, 2, -2, [[-1, 2], [1, 1], [3, 1], [2, 1]]),
    which(2, -1, -4, [[2, 1], [1, 4], [1, 3], [4, 1]]),
  ],
  threshold: [bias(2, 1, 14), bias(1, 3, 12), bias(4, 2, 20)],
  'all-times': [scaled(3), scaled(-1), scaled(10), scaled(-2)],
  collapse: [
    layers((x) => 2 * x - 1, (x) => x + 4, 3, 2),
    layers((x) => x + 2, (x) => 3 * x - 1, 4, 1),
    layers((x) => 3 * x - 2, (x) => 2 * x + 5, 2, 3),
  ],
  impossible: [
    beyond({ both: (a, b) => a + b === 2, any: (a, b) => a + b >= 1, one: (a, b) => a + b === 1, first: (a, b) => a === 1 && b === 0 }),
    beyond({ neither: (a, b) => a + b === 0, equal: (a, b) => a === b, 'not-both': (a, b) => a + b < 2, second: (a, b) => b === 1 && a === 0 }),
    beyond({ change: (a, b) => a !== b, both: (a, b) => a + b === 2, any: (a, b) => a + b >= 1, dark: (a, b) => a + b === 0 }),
  ],
  between: [comfort((a, b) => a - b - 0.5), comfort((a, b) => a + b - 1.5), comfort((a, b) => b - a + 0.5), comfort((a, b) => a + b - 0.5)],
}

export default checks
