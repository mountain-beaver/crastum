// State of the loss model: one prediction among five answers, and the answer that runs away.
import { Glide } from '../kit/motion.svelte'
import { START, type LessonModel } from '../types'
import { absolute, ANSWERS, mean, median, squared, WILD } from './math'

export type Section = 'square' | 'length' | 'wild' | 'knob'
export type Reply = 'lengths' | 'squares' | 'depends'
type Scene = Section | typeof START

/** The two predictions the opening argues about. */
export const RIVALS: readonly [number, number] = [12, 15]
export const P_MIN = 6
export const P_MAX = 30
/** On the curve the knob stops where its point still fits the picture. */
export const KNOB_MAX = 24
export const FAR_MIN = 17
export const FAR_MAX = 50
/** The right end of the number line: near, and with room for the runaway answer. */
export const NEAR_END = 32
export const FAR_END = 60
/** Where the curve is first stood on, and the other place with the same loss. */
export const KNOB_AT = 9
export const TWIN = 2 * mean(ANSWERS) - KNOB_AT
const BEGIN = 22
/** The goal of `wild`: the mean above all answers but the runaway one. */
const SECOND_FARTHEST = 16

const clamp = (v: number, min: number, max: number) => Math.max(min, Math.min(max, Math.round(v)))

export class LossModel implements LessonModel<Reply> {
  scene: Scene = $state(START)
  p = $state(BEGIN)
  far = $state(ANSWERS[WILD])
  /** The stretch of the curve already walked. */
  seen: readonly [number, number] = $state.raw([KNOB_AT, KNOB_AT])
  done = $state(false)
  touched = $state(false)
  guessed = $state(false)
  readonly end = new Glide(NEAR_END)

  readonly answers: readonly number[] = $derived(this.scene === 'wild' ? ANSWERS.map((a, i) => (i === WILD ? this.far : a)) : ANSWERS)
  readonly squares = $derived(squared(this.answers, this.p))
  readonly lengths = $derived(absolute(this.answers, this.p))
  readonly mean = $derived(mean(this.answers))
  readonly median = $derived(median(this.answers))

  show(scene: string) {
    if (scene === this.scene || ![START, 'square', 'length', 'wild', 'knob'].includes(scene)) return
    this.scene = scene as Scene
    this.p = this.scene === 'knob' ? KNOB_AT : BEGIN
    this.far = ANSWERS[WILD]
    this.seen = [KNOB_AT, KNOB_AT]
    this.done = false
    this.touched = false
    this.end.to(this.scene === 'wild' ? FAR_END : NEAR_END)
  }

  guess(option: Reply = 'depends') {
    this.guessed = true
    return { reply: option }
  }

  move(p: number) {
    this.p = clamp(p, P_MIN, this.scene === 'knob' ? KNOB_MAX : P_MAX)
    this.seen = [Math.min(this.seen[0], this.p), Math.max(this.seen[1], this.p)]
    this.touched = true
  }

  /** The learner let go here: is this the place that was asked for? */
  rest() {
    const wanted = this.scene === 'square' ? this.mean : this.scene === 'length' ? this.median : this.scene === 'knob' ? TWIN : null
    if (this.p === wanted) this.done = true
  }

  nudge(by: number) {
    this.move(this.p + by)
    this.rest()
  }

  moveFar(far: number) {
    this.far = clamp(far, FAR_MIN, FAR_MAX)
    this.touched = true
    if (this.scene === 'wild' && this.mean > SECOND_FARTHEST) this.done = true
  }

  stop() {
    this.end.stop()
  }
}
