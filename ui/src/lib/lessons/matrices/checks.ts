// Answers of the tasks, worked out again from the situation of each one (docs/lessons.md).
import { apply, compose, det, same, type Matrix, type Vec } from '../vectors/plane'
import type { Checks } from '../types'

const columns = (i: Vec, j: Vec): Matrix => ({ i, j })
/** The key of the offered answer that agrees with what was worked out. */
function pick<T>(offered: Readonly<Record<string, T>>, agrees: (value: T) => boolean): string {
  const found = Object.keys(offered).filter((k) => agrees(offered[k]))
  return found.length === 1 ? found[0] : 'none'
}

/** Matrices offered by their rows: the right one sends the unit arrows where the task says. */
function byRows(i: Vec, j: Vec, offered: Readonly<Record<string, readonly [Vec, Vec]>>): string {
  return pick(offered, ([top, bottom]) => same([top[0], bottom[0]], i) && same([top[1], bottom[1]], j))
}

/** Columns of a move given as a rule for points. */
function byRule(rule: (v: Vec) => Vec, offered: Readonly<Record<string, readonly [Vec, Vec]>>): string {
  return pick(offered, ([i, j]) => same(i, rule([1, 0])) && same(j, rule([0, 1])))
}

const lands = (m: Matrix, point: Vec, offered: Readonly<Record<string, Vec>>) => pick(offered, (v) => same(v, apply(m, point)))

const turn = columns([0, 1], [-1, 0])
const wide = (k: number) => columns([k, 0], [0, 1])
const tall = (k: number) => columns([1, 0], [0, k])

const pond = (area: number, m: Matrix) => area * Math.abs(det(m))
/** The unknown number for which the move is flat: the determinant is straight in it. */
function flattens(m: (t: number) => Matrix): number {
  const at0 = det(m(0))
  return -at0 / (det(m(1)) - at0)
}

/** The offered point that lands where `point` does. */
const meets = (m: Matrix, point: Vec, offered: Readonly<Record<string, Vec>>) => pick(offered, (v) => same(apply(m, v), apply(m, point)))

const checks: Checks = {
  'read-columns': [
    byRows([3, 1], [-2, 4], { columns: [[3, -2], [1, 4]], rows: [[3, 1], [-2, 4]], swapped: [[-2, 3], [4, 1]], upside: [[1, 4], [3, -2]] }),
    byRows([2, -3], [5, 1], { columns: [[2, 5], [-3, 1]], rows: [[2, -3], [5, 1]], swapped: [[5, 2], [1, -3]], upside: [[-3, 1], [2, 5]] }),
    byRows([-1, 4], [2, 3], { columns: [[-1, 2], [4, 3]], rows: [[-1, 4], [2, 3]], swapped: [[2, -1], [3, 4]], upside: [[4, 3], [-1, 2]] }),
  ],
  mirror: [
    byRule(([x, y]) => [-x, y], { right: [[-1, 0], [0, 1]], other: [[1, 0], [0, -1]], quarter: [[0, 1], [-1, 0]], half: [[-1, 0], [0, -1]] }),
    byRule(([x, y]) => [x, -y], { right: [[1, 0], [0, -1]], other: [[-1, 0], [0, 1]], quarter: [[0, 1], [1, 0]], half: [[-1, 0], [0, -1]] }),
    byRule(([x, y]) => [y, -x], { right: [[0, -1], [1, 0]], other: [[0, 1], [-1, 0]], quarter: [[0, 1], [1, 0]], half: [[-1, 0], [0, -1]] }),
  ],
  apply: [
    lands(columns([2, 1], [-1, 3]), [4, 2], { columns: [6, 10], rows: [10, 2], swapped: [0, 14], added: [5, 6] }),
    lands(columns([3, 0], [1, 2]), [2, 5], { columns: [11, 10], rows: [6, 12], swapped: [17, 4], added: [6, 7] }),
    lands(columns([1, 2], [-2, 1]), [3, 4], { columns: [-5, 10], rows: [11, -2], swapped: [-2, 11], added: [2, 7] }),
  ],
  'two-moves': [
    lands(compose(wide(3), turn), [2, 5], { right: [-15, 2], reversed: [-5, 6], clockwise: [15, -2], single: [6, 5] }),
    lands(compose(turn, wide(2)), [4, 1], { right: [-1, 8], reversed: [-2, 4], clockwise: [1, -8], single: [-1, 4] }),
    lands(compose(tall(2), turn), [3, 4], { right: [-4, 6], reversed: [-8, 3], clockwise: [4, -6], single: [3, 8] }),
  ],
  pond: [pond(4, columns([3, 1], [1, 2])), pond(6, columns([2, 1], [-1, 2])), pond(3, columns([4, 2], [1, 3]))],
  flatten: [flattens((t) => columns([2, 4], [3, t])), flattens((t) => columns([3, 6], [t, 4])), flattens((t) => columns([4, -2], [t, 3]))],
  'same-place': [
    meets(columns([1, 2], [2, 4]), [2, 0], { right: [0, 1], far: [0, 2], near: [1, 1], opposite: [-2, 0] }),
    meets(columns([1, 1], [3, 3]), [3, 0], { right: [0, 1], far: [0, 3], near: [1, 1], opposite: [-3, 0] }),
    meets(columns([2, 1], [4, 2]), [4, 0], { right: [0, 2], far: [0, 4], near: [2, 2], opposite: [-4, 0] }),
  ],
}

export default checks
