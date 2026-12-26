// State of the overfitting model: how flexible the curve is, how many throws it has seen and which
// others are on screen.
import { START, type LessonModel } from '../types'
import { BASE, BEST, ENOUGH, FIVE, fitPolynomial, KNOWN, missOf, NEW, PEEKED, TOP, typicalMiss } from './math'

export type Section = 'bend' | 'new' | 'curves' | 'more' | 'peek'
export type Reply = 'exact' | 'smooth' | 'unknown'
type Scene = Section | typeof START

export const COUNT_MAX = KNOWN.length
export const COUNT_STEP = 10

const clamp = (v: number, min: number, max: number) => Math.max(min, Math.min(max, Math.round(v)))

export class CurveModel implements LessonModel<Reply> {
  scene: Scene = $state(START)
  degree = $state(TOP)
  count = $state(BASE)
  /** The new throws are on screen. */
  shown = $state(false)
  /** The highest degree the learner has been to: the chart of errors is drawn up to it. */
  reached = $state(1)
  done = $state(false)
  touched = $state(false)
  guessed = $state(false)

  readonly known = $derived(KNOWN.slice(0, this.count))
  readonly curve = $derived(fitPolynomial(this.known, this.degree))
  readonly missKnown = $derived(typicalMiss(this.curve, this.known))
  readonly missNew = $derived(typicalMiss(this.curve, NEW))
  readonly missFive = $derived(typicalMiss(this.curve, FIVE))

  show(scene: string) {
    if (scene === this.scene || ![START, 'bend', 'new', 'curves', 'more', 'peek'].includes(scene)) return
    this.scene = scene as Scene
    this.degree = this.scene === START || this.scene === 'more' ? TOP : 1
    this.count = BASE
    this.shown = false
    this.reached = 1
    this.done = false
    this.touched = false
  }

  guess(option: Reply = 'unknown') {
    this.guessed = true
    return { reply: option }
  }

  setDegree(degree: number) {
    this.degree = clamp(degree, 1, TOP)
    this.reached = Math.max(this.reached, this.degree)
    this.touched = true
  }

  setCount(count: number) {
    this.count = clamp(count, BASE, COUNT_MAX)
    this.touched = true
  }

  toggleNew() {
    this.shown = !this.shown
    this.touched = true
    this.rest()
  }

  /** The learner stopped here: is it what was asked for? */
  rest() {
    const { scene, degree } = this
    const met =
      scene === 'bend' ? degree === TOP
      : scene === 'new' ? this.shown && this.missNew > missOf(1, NEW)
      : scene === 'curves' ? degree === BEST && this.reached === TOP
      : scene === 'more' ? degree === TOP && this.count === ENOUGH
      : scene === 'peek' ? degree === PEEKED
      : false
    if (met) this.done = true
  }

  stop() {}
}
