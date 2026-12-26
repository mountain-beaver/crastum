// Answers of the tasks, worked out again from the situation of each one (docs/lessons.md).
import type { Checks } from '../types'

/** Coefficients of a polynomial: one for each power from 0 to the degree. */
function degreeFor(points: number): number {
  let degree = 0
  while (degree + 1 < points) degree++
  return degree
}

const byChance = (labels: number) => 100 / labels

/** The model with the smallest miss on new data. [known, new] by option key. */
const best = (models: Readonly<Record<string, readonly [number, number]>>) => Object.keys(models).reduce((a, b) => (models[b][1] < models[a][1] ? b : a))

/** Small miss on known data means overfitting; then the cure depends on whether data can be had. */
function trouble(known: number, fresh: number, good: number, moreData: boolean): string {
  if (known > good) return 'simple'
  if (fresh > good) return moreData ? 'data' : 'smaller'
  return 'fine'
}

const checks: Checks = {
  degree: [degreeFor(6), degreeFor(8), degreeFor(12), degreeFor(4)],
  memoriser: [byChance(10), byChance(5), byChance(4), byChance(20)],
  pick: [
    best({ a: [0.1, 4], b: [1, 1.2], c: [3, 3.1] }),
    best({ a: [5, 5.2], b: [0.2, 7.5], c: [1.5, 1.9] }),
    best({ a: [2.1, 2.4], b: [4.8, 4.9], c: [0.3, 6] }),
  ],
  diagnose: [trouble(9, 9.5, 2, false), trouble(0.3, 8, 2, true), trouble(0.5, 7, 2, false)],
  cure: [null, null, null],
  leak: [null, null, null],
}

export default checks
