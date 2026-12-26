// Polynomials fitted by least squares, and the throws of a paper plane they are fitted to. Pure.
// The throws are invented for the lesson: a smooth hump plus noise, drawn once and written down here.
import type { Point } from '../linear-regression/math'

/** Angle in degrees and distance in metres. The first ten are the throws of the start. */
export const KNOWN: readonly Point[] = [
  [6, 3.8], [13, 4.5], [16, 5.8], [23, 7.3], [26, 8.9], [34, 10.4], [37, 10.4], [43, 8.1], [48, 7.1],
  [55, 5.3], [49, 7.4], [45, 8.3], [52, 5.9], [35, 10.5], [31, 9.5], [17, 6.1], [23, 7.8], [16, 5], [8, 3.6],
  [29, 9.5], [14, 5.2], [11, 4.1], [10, 3.2], [23, 8.1], [46, 8.7], [53, 6.6], [21, 7.5], [23, 8.2],
  [14, 4.7], [54, 6.1], [41, 9.4], [45, 8], [42, 8.7], [45, 8.2], [50, 8.6], [9, 3.6], [20, 6.7], [46, 9],
  [31, 8.6], [14, 4.7], [51, 7.2], [12, 4.6], [46, 8.6], [23, 7], [14, 4.9], [31, 9.6], [30, 9.6], [47, 8.3],
  [38, 10.4], [9, 5.3], [19, 5.6], [42, 9.7], [55, 6.1], [50, 7.4], [45, 8.8], [50, 8.4], [43, 9.8],
  [43, 9.6], [48, 9.1], [16, 6.2], [25, 7.7], [6, 4], [18, 6.6], [44, 8.6], [28, 9.3], [18, 6], [38, 9.8],
  [19, 6.6], [51, 7.2], [42, 9.9], [22, 6.6], [26, 8.5], [40, 10], [24, 8], [21, 7], [10, 4], [10, 4.7],
  [23, 7.6], [44, 9.2], [24, 7.9],
]

/** Thirty throws the curve is not fitted to. */
export const NEW: readonly Point[] = [
  [6.3, 3.5], [8.8, 4.2], [9.9, 4], [12.1, 4.7], [13.5, 5], [15.2, 5.8], [16.6, 5.3], [17.7, 5.5],
  [20.4, 6.3], [21.6, 7.5], [23.2, 8.1], [24.2, 8], [26.6, 8.8], [28.1, 8.7], [29.8, 9.1], [31.8, 9.3],
  [32.7, 10.6], [34.7, 9.7], [35.5, 9.7], [38.4, 9.6], [39.5, 9.8], [41, 9.3], [42.3, 9.3], [44.3, 8.6],
  [46.8, 9.2], [48.4, 7.7], [49.8, 7.2], [50.2, 7.6], [52.2, 6.6], [54.1, 6.8],
]

/** A small test set: choosing by it spoils it. */
export const FIVE: readonly Point[] = [
  [8, 4.1], [16, 5.3], [33.7, 10.4], [41.6, 9], [52.5, 6.8],
]

/** The angles of all throws lie here: it is mapped to [-1, 1], where the basis is well behaved. */
const DOMAIN: readonly [number, number] = [0, 60]

/** Legendre polynomials 0 to `degree` at x: columns that stay nearly independent. */
function basis(x: number, degree: number): number[] {
  const t = (2 * (x - DOMAIN[0])) / (DOMAIN[1] - DOMAIN[0]) - 1
  const p = [1, t]
  for (let n = 1; n < degree; n++) p.push(((2 * n + 1) * t * p[n] - n * p[n - 1]) / (n + 1))
  return p.slice(0, degree + 1)
}

/** The x that minimises |Ax - b|, by Householder reflections: the normal equations are never formed. */
export function leastSquares(A: readonly (readonly number[])[], b: readonly number[]): number[] {
  const R = A.map((row) => [...row])
  const y = [...b]
  const m = R.length
  const n = R[0].length
  for (let k = 0; k < n; k++) {
    let norm = 0
    for (let i = k; i < m; i++) norm = Math.hypot(norm, R[i][k])
    const v = R.map((row, i) => (i < k ? 0 : row[k]))
    v[k] += R[k][k] >= 0 ? norm : -norm
    const vv = v.reduce((s, a) => s + a * a, 0)
    if (!vv) continue
    const reflect = (column: (i: number) => number, set: (i: number, value: number) => void) => {
      let dot = 0
      for (let i = k; i < m; i++) dot += v[i] * column(i)
      const share = (2 * dot) / vv
      for (let i = k; i < m; i++) set(i, column(i) - share * v[i])
    }
    for (let j = k; j < n; j++) reflect((i) => R[i][j], (i, value) => (R[i][j] = value))
    reflect((i) => y[i], (i, value) => (y[i] = value))
  }
  const x = Array<number>(n).fill(0)
  for (let k = n - 1; k >= 0; k--) {
    let rest = y[k]
    for (let j = k + 1; j < n; j++) rest -= R[k][j] * x[j]
    x[k] = rest / R[k][k]
  }
  return x
}

/** The polynomial of at most `degree` with the smallest sum of squared misses on the points. */
export function fitPolynomial(points: readonly Point[], degree: number): (x: number) => number {
  const c = leastSquares(
    points.map(([x]) => basis(x, degree)),
    points.map(([, y]) => y),
  )
  return (x) => basis(x, degree).reduce((s, p, i) => s + c[i] * p, 0)
}

/** The typical miss: the root of the mean squared miss, in the units of y. */
export function typicalMiss(f: (x: number) => number, points: readonly Point[]): number {
  return Math.sqrt(points.reduce((s, [x, y]) => s + (f(x) - y) ** 2, 0) / points.length)
}

/** How many throws the learner starts with. */
export const BASE = 10
export const DEGREES: readonly number[] = [1, 2, 3, 4, 5, 6, 7, 8, 9]
export const TOP = 9

/** The typical miss on `test` of the curve of this degree fitted to the first `count` known throws. */
export const missOf = (degree: number, test: readonly Point[], count = BASE) => typicalMiss(fitPolynomial(KNOWN.slice(0, count), degree), test)

const smallest = (test: readonly Point[]) => DEGREES.reduce((best, d) => (missOf(d, test) < missOf(best, test) ? d : best))

/** The degree that does best on the new throws, and the one the five would pick. */
export const BEST = smallest(NEW)
export const PEEKED = smallest(FIVE)
/** The fewest throws, in tens, with which the highest degree does as well as the best one did on ten. */
export const ENOUGH = [10, 20, 30, 40, 50, 60, 70, 80].find((n) => missOf(TOP, NEW, n) <= missOf(BEST, NEW))!
