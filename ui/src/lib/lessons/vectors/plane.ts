// The flat plane shared by the lessons of arrows (vectors, matrices, eigenvectors): small vector
// arithmetic and the window the plane is seen through. Pure, no DOM.
import { View, type Box, type Span } from '../kit/view'

export type Vec = readonly [x: number, y: number]

export const ZERO: Vec = [0, 0]
export const add = (a: Vec, b: Vec): Vec => [a[0] + b[0], a[1] + b[1]]
export const sub = (a: Vec, b: Vec): Vec => [a[0] - b[0], a[1] - b[1]]
export const times = (k: number, a: Vec): Vec => [k * a[0], k * a[1]]
export const dot = (a: Vec, b: Vec): number => a[0] * b[0] + a[1] * b[1]
export const norm = (a: Vec): number => Math.hypot(a[0], a[1])
export const same = (a: Vec, b: Vec): boolean => Math.abs(a[0] - b[0]) < 1e-9 && Math.abs(a[1] - b[1]) < 1e-9

export const clamp = (v: number, min: number, max: number): number => Math.max(min, Math.min(max, v))
/** To the nearest multiple of `step`, without the dust of floating point and without -0. */
export const snap = (v: number, step: number): number => Number((Math.round(v / step) * step).toFixed(6)) || 0

/** One unit is as long on both axes; a strip at the top is left for the number in the corner. */
export function planeView(box: Box, x: Span, y: Span): View {
  const head = box.height < 420 ? 40 : 96
  return new View(x, y, { left: box.left, top: box.top + head, width: box.width, height: Math.max(1, box.height - head) }, true)
}

/** A linear move of the plane: its columns are the places where (1, 0) and (0, 1) land. */
export interface Matrix {
  i: Vec
  j: Vec
}

export const IDENTITY: Matrix = { i: [1, 0], j: [0, 1] }
/** Where the move sends a point: so many first columns and so many second ones. */
export const apply = (m: Matrix, v: Vec): Vec => add(times(v[0], m.i), times(v[1], m.j))
/** The factor of area; below zero the plane is turned over, at zero it is flat. */
export const det = (m: Matrix): number => m.i[0] * m.j[1] - m.j[0] * m.i[1]
/** `first` and then `then`, as one move. */
export const compose = (then: Matrix, first: Matrix): Matrix => ({ i: apply(then, first.i), j: apply(then, first.j) })
