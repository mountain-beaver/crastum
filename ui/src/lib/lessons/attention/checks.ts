// Answers of the tasks, worked out again from the situation of each one (docs/lessons.md).
import type { Checks } from '../types'
import { dot, type Vec } from '../vectors/plane'
import { softmax } from './math'

/** What a word takes: each content counted with its share. */
const taken = (parts: readonly (readonly [share: number, value: number])[]) => parts.reduce((sum, [share, value]) => sum + share * value, 0)

/** What a change of the question's length does to the largest share. */
function lengthened(scores: readonly number[], times: number): string {
  const before = Math.max(...softmax(scores))
  const after = Math.max(...softmax(scores.map((s) => s * times)))
  return after > before + 1e-9 ? 'sharper' : after < before - 1e-9 ? 'flatter' : 'same'
}

/** The first of the three written lines that does not hold: two scores and the first share. */
function slip(q: Vec, k1: Vec, k2: Vec, said: readonly [s1: number, s2: number], share: number): string {
  if (said[0] !== dot(q, k1)) return 'l1'
  if (said[1] !== dot(q, k2)) return 'l2'
  return Math.abs(softmax([said[0], said[1]])[0] - share) > 0.005 ? 'l3' : 'none'
}

/** Cells open in a table where a piece takes from itself and the earlier ones. */
const open = (pieces: number) => Array.from({ length: pieces }, (_, i) => i + 1).reduce((a, b) => a + b, 0)
/** Pieces the n-th one can take from. */
const inView = (n: number) => n

const checks: Checks = {
  bank: [null, null, null],
  mix: [taken([[0.75, 8], [0.25, 0]]), taken([[0.6, 10], [0.4, 5]]), taken([[0.5, 2], [0.3, 10], [0.2, 6]])],
  longer: [lengthened([2, 1, 0], 2), lengthened([4, 2, 0], 0.5), lengthened([1, 0, -1], 3)],
  'wrong-line': [
    slip([2, 1], [1, 3], [2, -1], [5, 5], 0.5),
    slip([3, 2], [2, -1], [0, 2], [8, 4], 0.98),
    slip([1, 2], [4, 0], [0, 1], [4, 2], 0.67),
  ],
  count: [open(8), open(10), inView(7)],
  'why-mask': [null, null, null],
  'heat-map': [null, null, null],
}

export default checks
