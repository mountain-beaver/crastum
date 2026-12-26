// State of the model of matrices: a guessed landing place, two columns held by hand, a mix of them,
// and two moves done one after another.
import { Glide } from '../kit/motion.svelte'
import { START, type LessonModel } from '../types'
import { apply, clamp, compose, det, IDENTITY, norm, same, snap, type Matrix, type Vec } from '../vectors/plane'
import { chain, FLAG, partly, POINT, PUZZLE, QUARTER, SKEWED, WANTED, type Move } from './math'

export type Section = 'columns' | 'mix' | 'order' | 'area'
export type Reply = 'hit' | 'miss' | 'stayed'
type Scene = Section | typeof START

const SCENES: readonly string[] = [START, 'columns', 'mix', 'order', 'area']
export const COLUMN_X = [-3, 3] as const
export const COLUMN_Y = [-2, 3] as const
export const COUNT = 2

export class MatrixModel implements LessonModel<Reply> {
  scene: Scene = $state(START)
  /** Where the learner thinks the point goes. */
  spot: Vec = $state.raw(POINT)
  guessed = $state(false)
  /** How far the move of the opening has gone. */
  readonly motion = new Glide(0)
  /** The columns the learner holds. */
  held: Matrix = $state.raw(IDENTITY)
  across = $state(1)
  up = $state(0)
  moves: readonly Move[] = $state.raw([])
  /** How far the last move has gone. */
  readonly last = new Glide(1)
  done = $state(false)
  touched = $state(false)

  /** The paper of the opening on its way. */
  readonly opening = $derived<Matrix>({
    i: [1 + (PUZZLE.i[0] - 1) * this.motion.value, PUZZLE.i[1] * this.motion.value],
    j: [PUZZLE.j[0] * this.motion.value, 1 + (PUZZLE.j[1] - 1) * this.motion.value],
  })
  /** Where the mix of the two columns ends. */
  readonly mixed = $derived(apply(PUZZLE, [this.across, this.up]))
  /** The moves made so far, the last one still on its way. */
  readonly shown = $derived.by((): Matrix => {
    const move = this.moves.at(-1)
    return move ? compose(partly(move, this.last.value), chain(this.moves.slice(0, -1))) : IDENTITY
  })
  /** The same moves once they have arrived. */
  readonly product = $derived(chain(this.moves))
  readonly area = $derived(det(this.held))

  show(scene: string) {
    if (scene === this.scene || !SCENES.includes(scene)) return
    this.scene = scene as Scene
    this.motion.set(this.guessed ? 1 : 0)
    this.held = scene === 'area' ? SKEWED : IDENTITY
    this.across = 1
    this.up = 0
    this.moves = []
    this.last.set(1)
    this.done = false
    this.touched = false
  }

  point(v: Vec) {
    if (this.guessed) return
    this.touched = true
    this.spot = [clamp(snap(v[0], 0.5), -3, 5), clamp(snap(v[1], 0.5), -1, 4)]
  }

  guess() {
    this.guessed = true
    this.motion.to(1, 1400)
    const reply: Reply = same(this.spot, apply(PUZZLE, POINT)) ? 'hit' : same(this.spot, POINT) ? 'stayed' : 'miss'
    return { reply }
  }

  /** Puts the tip of one column somewhere. */
  set(column: 'i' | 'j', v: Vec) {
    this.touched = true
    const to: Vec = [clamp(snap(v[0], 0.5), ...COLUMN_X), clamp(snap(v[1], 0.5), ...COLUMN_Y)]
    this.held = column === 'i' ? { i: to, j: this.held.j } : { i: this.held.i, j: to }
    const { i, j } = this.held
    if (this.scene === 'columns' && same(i, QUARTER.i) && same(j, QUARTER.j)) this.done = true
    if (this.scene === 'area' && this.area === 0 && norm(i) > 0 && norm(j) > 0) this.done = true
  }

  mix(across: number, up: number) {
    this.touched = true
    this.across = clamp(snap(across, 1), -COUNT, COUNT)
    this.up = clamp(snap(up, 1), -COUNT, COUNT)
    if (same(this.mixed, FLAG)) this.done = true
  }

  /** One more move; after two of them the next one begins a new pair. */
  make(move: Move) {
    this.touched = true
    this.moves = this.moves.length >= WANTED.length ? [move] : [...this.moves, move]
    this.last.set(0)
    this.last.to(1)
    if (this.moves.join() === WANTED.join()) this.done = true
  }

  stop() {
    this.motion.stop()
    this.last.stop()
  }
}
