// State of the linear regression model: the line the learner lays, the two children that can be
// moved, and the age asked about beyond the data.
import { Morph, type Graph } from '../kit/motion.svelte'
import { START, type LessonModel } from '../types'
import { CHILDREN, FIT, firstFailure, fitLine, MIDDLE, OLDEST, squares, through, type Fit, type Point } from './math'

export type Section = 'lay' | 'knobs' | 'best' | 'beyond'
export type Reply = 'adult' | 'two' | 'giant'
type Scene = Section | typeof START

const window = (x: Graph['x'], y: Graph['y']): Graph => ({ f: () => 0, x, y })
/** The children fill the picture. */
export const NEAR = window([2, 12], [78, 176])
/** With age 0, where the intercept is read. */
export const FROM_ZERO = window([-1, 12], [52, 172])
/** Up to 30 years. */
export const FAR = window([0, 33], [40, 292])

/** Where the hands of the line sit. */
export const LEFT_X = 3.5
export const RIGHT_X = 10.5
export const END_MIN = 84
export const END_MAX = 155
/** The left hand and the middle child stand under the readout on a phone: not as high. */
export const LEFT_MAX = 138
export const K_MAX = 12
export const B_MIN = 70
export const B_MAX = 120
export const CHILD_MIN = 96
export const CHILD_MAX = 155
export const MIDDLE_MAX = 138
export const AGE_MIN = 11
export const AGE_MAX = 30
/** The sum of squares that counts as a good line. */
export const GOOD = 130
/** The two answers the knobs have to give: [age, height]. */
export const TARGETS: readonly Point[] = [[4, 104], [10, 140]]
/** The first age at which the line is off by more than this many centimetres. */
export const LIMIT_CM = 10
export const BREAKS_AT = firstFailure(LIMIT_CM)

const LAID: Fit = { k: 2, b: 108 }
const TURNED: Fit = { k: 3, b: 88 }
const clamp = (v: number, min: number, max: number) => Math.max(min, Math.min(max, v))
const round = (v: number, step: number) => Math.round(v / step) * step

export class LineModel implements LessonModel<Reply> {
  scene: Scene = $state(START)
  /** The line the learner sets in `lay` and `knobs`. */
  own: Fit = $state.raw(LAID)
  middle = $state(CHILDREN[MIDDLE][1])
  oldest = $state(CHILDREN[OLDEST][1])
  age = $state(AGE_MIN)
  done = $state(false)
  touched = $state(false)
  guessed = $state(false)
  readonly curve = new Morph(NEAR)

  readonly points: readonly Point[] = $derived(
    this.scene === 'best'
      ? CHILDREN.map((p, i): Point => (i === MIDDLE ? [p[0], this.middle] : i === OLDEST ? [p[0], this.oldest] : p))
      : CHILDREN,
  )
  /** The line on screen: the learner's own, or the best one for the points as they are. */
  readonly line: Fit = $derived(this.scene === 'lay' || this.scene === 'knobs' ? this.own : this.scene === 'best' ? fitLine(this.points) : FIT)
  readonly sum = $derived(squares(this.points, this.line))

  show(scene: string) {
    if (scene === this.scene || ![START, 'lay', 'knobs', 'best', 'beyond'].includes(scene)) return
    this.scene = scene as Scene
    this.own = this.scene === 'knobs' ? TURNED : LAID
    this.middle = CHILDREN[MIDDLE][1]
    this.oldest = CHILDREN[OLDEST][1]
    this.age = AGE_MIN
    this.done = false
    this.touched = false
    this.curve.to(this.#window())
  }

  #window(): Graph {
    if (this.scene === 'beyond' || (this.scene === START && this.guessed)) return FAR
    return this.scene === 'knobs' ? FROM_ZERO : NEAR
  }

  guess(option: Reply = 'giant') {
    this.guessed = true
    this.curve.to(FAR)
    return { reply: option, values: { h: String(Math.round(FIT.k * 30 + FIT.b)) } }
  }

  // ---------------------------------------------------------------- the line by hand

  /** One hand moves, the other stays. */
  moveEnd(side: 'left' | 'right', y: number) {
    const next = round(clamp(y, END_MIN, side === 'left' ? LEFT_MAX : END_MAX), 0.5)
    const left = side === 'left' ? next : this.end(LEFT_X)
    const right = side === 'right' ? next : this.end(RIGHT_X)
    this.own = through([LEFT_X, left], [RIGHT_X, right])
    this.touched = true
    if (this.scene === 'lay' && this.sum <= GOOD) this.done = true
  }

  end(x: number): number {
    return this.own.k * x + this.own.b
  }

  nudgeEnd(side: 'left' | 'right', by: number) {
    this.moveEnd(side, this.end(side === 'left' ? LEFT_X : RIGHT_X) + by)
  }

  // ---------------------------------------------------------------- the two knobs

  setKnobs(k: number, b: number) {
    this.own = { k: clamp(k, 0, K_MAX), b: clamp(b, B_MIN, B_MAX) }
    this.touched = true
    if (this.scene === 'knobs' && TARGETS.every(([x, y]) => Math.abs(this.end(x) - y) < 1e-6)) this.done = true
  }

  // ---------------------------------------------------------------- the best line

  moveChild(which: 'middle' | 'oldest', y: number) {
    this[which] = Math.round(clamp(y, CHILD_MIN, which === 'middle' ? MIDDLE_MAX : CHILD_MAX))
    this.touched = true
    if (this.scene === 'best' && this.line.k < 5) this.done = true
  }

  /** The two heights as they were measured; a goal already met stays met. */
  putBack() {
    this.middle = CHILDREN[MIDDLE][1]
    this.oldest = CHILDREN[OLDEST][1]
    this.touched = false
  }

  nudgeChild(which: 'middle' | 'oldest', by: number) {
    this.moveChild(which, this[which] + by)
  }

  // ---------------------------------------------------------------- beyond the data

  setAge(age: number) {
    this.age = clamp(Math.round(age), AGE_MIN, AGE_MAX)
    this.touched = true
  }

  /** The learner stopped at this age. */
  rest() {
    if (this.scene === 'beyond' && this.age === BREAKS_AT) this.done = true
  }

  stop() {
    this.curve.stop()
  }
}
