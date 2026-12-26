// Answers of the tasks, worked out again from the situation of each one (docs/lessons.md).
import type { Checks } from '../types'

/** The moment when the share 1/parts is covered, if it doubles every `step` and is full at `full`. */
const share = (full: number, step: number, parts: number) => full - step * Math.log2(parts)
/** The fewest steps of multiplying by `factor` to get from `start` to at least `goal`. */
function steps(start: number, factor: number, goal: number): number {
  let n = 0
  for (let v = start; v < goal; v *= factor) n++
  return n
}
/** log of factor·a, when the log of a is n. */
const product = (base: number, n: number, factor: number) => Math.log(base ** n * factor) / Math.log(base)
/** Where `target` stands on a logarithmic axis with 1 at 0 and `mark` at `cm`. */
const place = (mark: number, cm: number, target: number) => (cm * Math.log(target)) / Math.log(mark)
/** The mass after a short time, from the speed it has now. */
const later = (grams: number, seconds: number) => grams + grams * seconds

const checks: Checks = {
  'before-full': [share(240, 20, 4), share(30, 3, 8), share(24, 2, 16), share(90, 15, 8)],
  // A factor above 1 overtakes any line: the key follows from no particular number.
  outrun: ['over', 'over', 'over', 'over'],
  town: ['l3', 'l2', 'l4', 'l3'],
  'how-many': [steps(1, 2, 1000), steps(100, 2, 5000), steps(5, 3, 1000), steps(4, 10, 1000000)],
  'more-times': [product(2, 6, 32), product(2, 7, 4), product(10, 3, 1000), product(3, 4, 9)],
  scale: [place(10, 4, 1000), place(2, 3, 16), place(10, 5, 10000), place(3, 2, 81)],
  'a-moment-later': [later(50, 0.1), later(200, 0.02), later(30, 0.1), later(80, 0.05)],
}

export default checks
