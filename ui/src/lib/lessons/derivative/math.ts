// The three curves of the lesson and slopes measured on them. Pure.
import type { Graph } from '../kit/motion.svelte'
import type { Span } from '../kit/view'

/** The train: metres after x seconds. */
export const TRAIN: Graph = { f: (x) => x * x, x: [-0.12, 4.4], y: [-1.6, 17.6] }
export const AT = 2
export const SPEED = 4

/** A hill and a hollow, flat exactly at -1 and 1. */
export const WAVE: Graph = { f: (x) => (x * x * x) / 3 - x, x: [-2.3, 2.3], y: [-2.1, 2.1] }
export const waveSlope = (x: number) => x * x - 1
export const WAVE_SLOPE_Y: Span = [-1.9, 4.9]

/** A corner at 0: no zoom makes it straight. */
export const CORNER: Graph = { f: Math.abs, x: [-2.5, 2.5], y: [-0.7, 2.7] }

/** Slope of the straight line through two points of a curve. */
export const secant = (f: (x: number) => number, at: number, h: number) => (f(at + h) - f(at)) / h

/** The window of a graph, enlarged `times` around one of its points. */
export function zoomed(graph: Graph, at: number, times: number): Graph {
  const y = graph.f(at)
  const span = ([from, to]: Span, around: number): Span => [around + (from - around) / times, around + (to - around) / times]
  return { f: graph.f, x: span(graph.x, at), y: span(graph.y, y) }
}
