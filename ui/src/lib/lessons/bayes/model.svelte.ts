// State of the Bayes model: the three knobs, who has been tested, and which group is divided by.
import { Glide } from '../kit/motion.svelte'
import { START, type LessonModel } from '../types'
import { again, counts, real, type Knobs } from './math'

export type Section = 'crowd' | 'formula' | 'again' | 'reverse'
export type Reply = 'high' | 'half' | 'low'
type Scene = Section | typeof START

export const RARE_MAX = 500
export const ERROR_MAX = 50
const SCENES: readonly string[] = [START, 'crowd', 'formula', 'again', 'reverse']
const PLAIN: Knobs = { rare: 10, miss: 10, alarm: 10 }
/** The second test starts where the first answer is exactly one half. */
const COMMON = 100
const STEP_MS = 900
const clamp = (v: number, min: number, max: number) => Math.max(min, Math.min(max, Math.round(v)))

export class BayesModel implements LessonModel<Reply> {
  scene: Scene = $state(START)
  done = $state(false)
  knobs: Knobs = $state.raw(PLAIN)
  /** The opening guess is made. */
  guessed = $state(false)
  /** The first and the second test have been run. */
  tested = $state(false)
  twice = $state(false)
  /** 0: one crowd. 1: the positive ones have stepped aside. */
  readonly aside = new Glide(0)
  readonly asideAgain = new Glide(0)
  /** Which group the share is taken of. */
  base: 'have' | 'positive' = $state('positive')

  readonly counts = $derived(counts(this.knobs))
  readonly second = $derived(again(this.counts, this.knobs))
  readonly positive = $derived(this.counts.found + this.counts.false)
  /** Chance that a positive one has it. */
  readonly after = $derived(real(this.counts.found, this.counts.false))
  readonly afterTwo = $derived(real(this.second.found, this.second.false))
  /** Share of those who have it that the test finds. */
  readonly catches = $derived(this.counts.found / this.counts.sick)

  show(scene: string) {
    if (scene === this.scene || !SCENES.includes(scene)) return
    this.scene = scene as Scene
    this.done = false
    this.base = 'positive'
    this.knobs = scene === 'again' ? { ...PLAIN, rare: COMMON } : PLAIN
    this.twice = false
    this.asideAgain.set(0)
    const tested = scene === START ? this.guessed : scene !== 'crowd'
    this.tested = tested
    if (tested) this.aside.to(1, STEP_MS)
    else this.aside.to(0)
  }

  guess(option: Reply = 'high') {
    this.guessed = true
    this.tested = true
    this.aside.to(1, STEP_MS)
    return { reply: option }
  }

  turn(change: Partial<Knobs>) {
    const k = { ...this.knobs, ...change }
    this.knobs = { rare: clamp(k.rare, 1, RARE_MAX), miss: clamp(k.miss, 0, ERROR_MAX), alarm: clamp(k.alarm, 0, ERROR_MAX) }
    this.judge()
  }

  /** Tests everybody, or gathers them back into one crowd. */
  test() {
    this.tested = !this.tested
    this.aside.to(this.tested ? 1 : 0, STEP_MS)
    this.judge()
  }

  /** The second test of those who stepped aside, or its undoing. */
  retest() {
    this.twice = !this.twice
    this.asideAgain.to(this.twice ? 1 : 0, STEP_MS)
    this.judge()
  }

  choose(base: 'have' | 'positive') {
    this.base = base
  }

  private judge() {
    const c = this.counts
    const met =
      (this.scene === 'crowd' && this.tested && c.found > c.false) ||
      (this.scene === 'formula' && Math.abs(this.after - 0.5) <= 0.005) ||
      (this.scene === 'again' && this.twice && Math.abs(this.afterTwo - 0.5) <= 0.05) ||
      (this.scene === 'reverse' && this.knobs.miss > 0 && this.knobs.alarm > 0 && Math.abs(this.catches - this.after) <= 0.015)
    if (met) this.done = true
  }

  stop() {
    this.aside.stop()
    this.asideAgain.stop()
  }
}
