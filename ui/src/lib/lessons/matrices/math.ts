// The moves of the lesson on matrices and the figure they are seen on. Pure.
import { apply, compose, IDENTITY, type Matrix, type Vec } from '../vectors/plane'

/** The move of the opening, and the point whose landing place is guessed. */
export const PUZZLE: Matrix = { i: [2, 1], j: [-1, 1] }
export const POINT: Vec = [1, 2]
/** So many of each column lead to the flag. */
export const FLAG: Vec = apply(PUZZLE, [2, -1])
/** What the learner is asked to build from the two columns. */
export const QUARTER: Matrix = { i: [0, 1], j: [-1, 0] }
export const STRETCH: Matrix = { i: [2, 0], j: [0, 1] }
/** Where the area section begins: a move that is nowhere near flat. */
export const SKEWED: Matrix = { i: [2, 0.5], j: [0.5, 1.5] }

export type Move = 'turn' | 'stretch'
export const WANTED: readonly Move[] = ['stretch', 'turn']
const MOVES: Readonly<Record<Move, Matrix>> = { turn: QUARTER, stretch: STRETCH }

/** A move done only partly: a turn goes round by its angle, a stretch grows. */
export function partly(move: Move, u: number): Matrix {
  if (move === 'stretch') return { i: [1 + u, 0], j: [0, 1] }
  const angle = (u * Math.PI) / 2
  return u >= 1 ? QUARTER : { i: [Math.cos(angle), Math.sin(angle)], j: [-Math.sin(angle), Math.cos(angle)] }
}

export const chain = (moves: readonly Move[]): Matrix => moves.reduce((m, move) => compose(MOVES[move], m), IDENTITY)

/** The letter F: unlike a square it shows which way it was turned and whether it was turned over. */
export const FIGURE: readonly Vec[] = [[0, 0], [0.3, 0], [0.3, 0.6], [0.7, 0.6], [0.7, 0.9], [0.3, 0.9], [0.3, 1.2], [0.9, 1.2], [0.9, 1.5], [0, 1.5]]
export const SQUARE: readonly Vec[] = [[0, 0], [1, 0], [1, 1], [0, 1]]
