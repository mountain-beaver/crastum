// Answers of the tasks, worked out again from the situation of each one (docs/lessons.md).
import type { Checks } from '../types'

/** What the machine "c − x²" gives. */
const value = (c: number, x: number) => c - x ** 2
/** g(x) = f(x + added): the top moves to where x + added is the old top. */
const peak = (top: number, added: number) => top - added
/** The input of a machine that multiplies by k, then adds b, and gave out. */
const source = (k: number, b: number, out: number) => (out - b) / k
/** The way back from the machine "k·x + b". */
const inverse = (k: number, b: number) => (y: number) => (y - b) / k

const checks: Checks = {
  value: [value(10, -3), value(20, -4), value(30, -5), value(8, -3)],
  peak: [peak(1, -3), peak(5, 2), peak(-1, -4), peak(-2, 3)],
  // "later" puts t minus the hours inside, "warmer" adds the degrees outside.
  'other-town': ['b', 'a', 'c', 'd'],
  'not-function': [null, null, null, null],
  'first-wrong': [null, null, null, null],
  'undo-number': [source(3, 12, 45), source(4, 8, 40), source(5, 15, 50), source(3, -6, 21)],
  'undo-rule': [inverse(2, -6), inverse(5, 10), inverse(1 / 3, 4), inverse(4, -1)],
}

export default checks
