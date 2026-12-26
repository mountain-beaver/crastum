// State of the exponential model: a day of the pond, a race of doubling against a line, a number
// whose doublings are counted, a ruler that multiplies and a base that is tuned.
import { short } from '../kit/format'
import { Glide } from '../kit/motion.svelte'
import { START, type LessonModel } from '../types'
import { BIG, covered, firstAhead, FULL_DAY, isNatural, SMALL, SOUGHT, STEPS_PER_DAY } from './math'

export type Section = 'race' | 'log' | 'ruler' | 'base'
export type Reply = 'half' | 'last' | 'early' | 'near'
type Scene = Section | typeof START

const SCENES: readonly string[] = [START, 'race', 'log', 'ruler', 'base']
export const DAY_MIN = 1
export const RACE_DAYS = 16
export const AMOUNT_MAX = 64
export const FACTOR_MAX = 64
export const BASE_MIN = 1.5
export const BASE_MAX = 4
export const AT_MIN = -1
export const AT_MAX = 1.4
const clamp = (v: number, min: number, max: number) => Math.max(min, Math.min(max, v))
const whole = (v: number, min: number, max: number) => Math.round(clamp(v, min, max))

export class ExponentialModel implements LessonModel<Reply> {
  scene: Scene = $state(START)
  /** The day the learner points at on the pond. */
  day = $state(15)
  guessed: number | null = $state(null)
  /** The day the pond is drawn for. */
  readonly pond = new Glide(15)
  race = $state(4)
  step = $state(0)
  amount = $state(5)
  factor = $state(1)
  base = $state(2)
  at = $state(1)
  done = $state(false)
  touched = $state(false)

  readonly gain = $derived(STEPS_PER_DAY[this.step])

  show(scene: string) {
    if (scene === this.scene || !SCENES.includes(scene)) return
    this.scene = scene as Scene
    this.done = false
    this.touched = false
    this.day = this.guessed === null ? 15 : FULL_DAY - 1
    this.pond.set(this.day)
    this.race = 4
    this.step = 0
    this.amount = 5
    this.factor = 1
    this.base = 2
    this.at = 1
  }

  // ---------------------------------------------------------------- the pond

  point(day: number) {
    this.touched = true
    this.day = whole(day, DAY_MIN, FULL_DAY)
    if (this.guessed !== null) this.pond.set(this.day)
  }

  guess() {
    const day = this.day
    this.guessed = day
    this.day = FULL_DAY - 1
    this.pond.set(day)
    this.pond.to(this.day, 1800)
    const reply: Reply = day === FULL_DAY - 1 ? 'half' : day === FULL_DAY ? 'last' : day <= 20 ? 'early' : 'near'
    return { reply, values: { value: short(day), share: `1/${short(1 / covered(day), 0)}` } }
  }

  // ---------------------------------------------------------------- the race

  run(day: number) {
    this.touched = true
    this.race = whole(day, 0, RACE_DAYS)
  }

  pace(step: number) {
    this.touched = true
    this.step = whole(step, 0, STEPS_PER_DAY.length - 1)
  }

  /** Let go on a day: the longest stride is still overtaken, and this is the first such day. */
  mark() {
    if (this.step === STEPS_PER_DAY.length - 1 && this.race === firstAhead(this.gain)) this.done = true
  }

  // ---------------------------------------------------------------- how many doublings

  take(amount: number) {
    this.touched = true
    this.amount = whole(amount, 1, AMOUNT_MAX)
  }

  settle() {
    if (this.amount === SOUGHT) this.done = true
  }

  // ---------------------------------------------------------------- the ruler

  slide(factor: number) {
    this.touched = true
    this.factor = whole(factor, 1, FACTOR_MAX)
  }

  read() {
    if (this.factor === BIG / SMALL) this.done = true
  }

  // ---------------------------------------------------------------- the base

  tune(base: number) {
    this.touched = true
    this.base = Math.round(clamp(base, BASE_MIN, BASE_MAX) * 100) / 100
  }

  fix() {
    if (isNatural(this.base)) this.done = true
  }

  visit(x: number) {
    this.touched = true
    this.at = Math.round(clamp(x, AT_MIN, AT_MAX) * 10) / 10
  }

  stop() {
    this.pond.stop()
  }
}
