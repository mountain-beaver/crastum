// State of the backpropagation model: what was nudged, how far the way back has come, and the knobs
// of the two roads, the closed bend and the long chain.
import { Play } from '../kit/motion.svelte'
import { START, type LessonModel } from '../types'
import { BEGIN, forward, fork, FORK, KNOBS, nudge, ORDER, steps, strongest, survives, type Knob, type Knobs } from './math'

export type Section = 'nudge' | 'back' | 'meet' | 'closed' | 'vanish'
export type Reply = 'each' | 'part' | 'one'
type Scene = Section | typeof START

const SCENES: readonly string[] = [START, 'nudge', 'back', 'meet', 'closed', 'vanish']
export const W3_MAX = 2
export const W1_MAX = 1.5
export const W1_STEP = 0.3
export const RATE = { min: 0.2, max: 1.6, step: 0.05, begin: 0.5 } as const

const tidy = (v: number) => Number(v.toFixed(4)) || 0

export class BackModel implements LessonModel<Reply> {
  scene: Scene = $state(START)
  done = $state(false)
  guessed = $state(false)
  /** Knobs already nudged, and the last one. */
  nudged: readonly Knob[] = $state.raw([])
  last: Knob | null = $state(null)
  runs = $state(0)
  /** A wrong pick of the knob that matters most. */
  missed: Knob | null = $state(null)
  /** Slopes opened on the way back. */
  opened = $state(0)
  mistake = $state(false)
  /** The slopes are also shown as nudging finds them. */
  checked = $state(false)
  w3: number = $state(FORK.w3)
  w1 = $state(BEGIN.w1)
  rate: number = $state(RATE.begin)
  readonly play = new Play()

  readonly knobs = $derived.by((): Knobs => (this.scene === 'closed' ? { ...BEGIN, w1: this.w1 } : BEGIN))
  readonly run = $derived(forward(this.knobs))
  readonly all = $derived(this.nudged.length === KNOBS.length)
  readonly step = $derived(steps(BEGIN)[Math.min(this.opened, ORDER.length - 1)])
  readonly two = $derived(fork(this.w3))

  /** How many slopes, from the end, are on the picture now. */
  readonly known = $derived.by(() => {
    if (this.scene === 'closed') return ORDER.length
    if (this.scene === 'back') return this.opened
    return this.scene === START && this.guessed ? Math.floor(this.play.at + 1e-6) : 0
  })

  show(scene: string) {
    if (scene === this.scene || !SCENES.includes(scene)) return
    this.scene = scene as Scene
    if (scene !== START) this.play.stop()
    else if (this.guessed) this.play.at = ORDER.length
    this.done = false
    this.nudged = []
    this.last = null
    this.runs = 0
    this.missed = null
    this.opened = 0
    this.mistake = false
    this.checked = false
    this.w3 = FORK.w3
    this.w1 = BEGIN.w1
    this.rate = RATE.begin
  }

  guess(option: Reply = 'one') {
    this.guessed = true
    this.play.start(ORDER.length, () => 420)
    return { reply: option }
  }

  /** A knob button: first it nudges the knob; once all were nudged it names the strongest one. */
  knob(name: Knob) {
    if (!this.all) {
      this.last = name
      this.runs += 1
      if (!this.nudged.includes(name)) this.nudged = [...this.nudged, name]
      return
    }
    const right = name === strongest(BEGIN)
    this.missed = right ? null : name
    if (right) this.done = true
  }

  slopeByNudge(name: Knob): number {
    return nudge(this.knobs, name).slope
  }

  choose(i: 0 | 1) {
    if (this.opened >= ORDER.length) return
    if (i !== this.step.right) {
      this.mistake = true
      return
    }
    this.mistake = false
    this.opened += 1
    if (this.opened === ORDER.length) this.done = true
  }

  /** After the way back: once more, or compare with nudging. */
  again() {
    this.opened = 0
    this.checked = false
    this.mistake = false
  }

  compare() {
    this.checked = true
  }

  setW3(w3: number) {
    this.w3 = tidy(w3)
  }

  setW1(w1: number) {
    this.w1 = tidy(w1)
    if (forward({ ...BEGIN, w1: this.w1 }).a < 0) this.done = true
  }

  setRate(rate: number) {
    this.rate = tidy(rate)
  }

  /** The learner let go of the slider: passing through the right value does not count. */
  rest() {
    if (this.scene === 'meet' && this.w3 + FORK.w2 === 0) this.done = true
    if (this.scene === 'vanish' && survives(this.rate)) this.done = true
  }

  stop() {
    this.play.stop()
  }
}
