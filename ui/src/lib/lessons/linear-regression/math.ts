// A straight line through points: its misses, the sum of their squares and the line with the
// smallest one. Pure. The data are invented for the lesson; the numbers of the tasks are apart
// (checks.ts).

export type Point = readonly [x: number, y: number]

export interface Fit {
  /** Slope: how much y grows for one unit of x. */
  k: number
  /** Intercept: the value at x = 0. */
  b: number
}

/** Age in years and height in centimetres of nine children. */
export const CHILDREN: readonly Point[] = [
  [3, 98], [4, 99], [5, 112], [6, 111], [7, 125], [8, 124], [9, 138], [10, 137], [11, 147],
]
/** The child of the middle age and the oldest one: the two the learner can move. */
export const MIDDLE = 4
export const OLDEST = 8

/** How growth really goes after the last child, roughly: it slows down and stops. */
const LATER: readonly Point[] = [[11, 146], [12, 151], [13, 157], [14, 163], [15, 168], [16, 171], [17, 172], [18, 173]]

export const at = ({ k, b }: Fit, x: number) => k * x + b

/** Actual minus predicted: positive when the point lies above the line. */
export const miss = (fit: Fit, [x, y]: Point) => y - at(fit, x)

export const squares = (points: readonly Point[], fit: Fit) => points.reduce((sum, p) => sum + miss(fit, p) ** 2, 0)

/** The line with the smallest sum of squared misses, by the formula for two knobs. */
export function fitLine(points: readonly Point[]): Fit {
  const n = points.length
  const mx = points.reduce((s, p) => s + p[0], 0) / n
  const my = points.reduce((s, p) => s + p[1], 0) / n
  const k = points.reduce((s, [x, y]) => s + (x - mx) * (y - my), 0) / points.reduce((s, [x]) => s + (x - mx) ** 2, 0)
  return { k, b: my - k * mx }
}

/** The line through two places. */
export function through([x1, y1]: Point, [x2, y2]: Point): Fit {
  const k = (y2 - y1) / (x2 - x1)
  return { k, b: y1 - k * x1 }
}

export const FIT = fitLine(CHILDREN)

export function realHeight(age: number): number {
  const i = LATER.findIndex(([a]) => a >= age)
  if (i < 0) return LATER[LATER.length - 1][1]
  if (i === 0) return LATER[0][1]
  const [[a0, h0], [a1, h1]] = [LATER[i - 1], LATER[i]]
  return h0 + ((h1 - h0) * (age - a0)) / (a1 - a0)
}

/** The first whole year past the data at which the best line is off by more than `limit` cm. */
export function firstFailure(limit: number): number {
  let age = CHILDREN[CHILDREN.length - 1][0]
  while (at(FIT, age) - realHeight(age) <= limit) age++
  return age
}
