// Answers of the tasks, worked out again from the situation of each one (docs/lessons.md).
import type { Checks } from '../types'

/** Of everything flagged, the share that is really what was looked for. */
const amongFlagged = (right: number, wrong: number) => right / (right + wrong)
/** Bayes' rule: the chance before, how often the sign shows when it is so and when it is not. */
const after = (before: number, whenSo: number, whenNot: number) => amongFlagged(before * whenSo, (1 - before) * whenNot)
const shareOf = (part: number, whole: number) => part / whole

const checks: Checks = {
  flagged: [amongFlagged(18, 42), amongFlagged(180, 120), amongFlagged(9, 36), amongFlagged(80, 120)],
  rates: [after(0.2, 0.4, 0.05), after(0.4, 0.05, 0.02), after(0.2, 0.7, 0.25), after(0.25, 1, 0.5)],
  'two-towns': [null, null, null],
  second: [after(0.5, 0.9, 0.3), after(0.2, 0.9, 0.1), after(0.6, 0.5, 0.25), after(0.25, 0.9, 0.3)],
  'same-error': [null, null, null],
  claim: [null, null, null],
  'turn-round': [shareOf(10, 50), shareOf(12, 30), shareOf(6, 24), shareOf(15, 20)],
}

export default checks
