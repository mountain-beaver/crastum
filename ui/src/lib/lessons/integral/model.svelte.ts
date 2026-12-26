// State of the integral model: the race, the number of strips, and the right edge of an area in the
// three scenes that move one.
import { Play } from '../kit/motion.svelte'
import { START, type LessonModel } from '../types'
import { AREA_ASKED, BEHIND, cube, FALL, FEWEST, FROM, place, RACE, SPAN, sums, walk } from './math'

export type Section = 'strips' | 'signed' | 'running' | 'anti'
export type Reply = 'anna' | 'boris' | 'even'
type Scene = Section | typeof START

const SCENES: readonly string[] = [START, 'strips', 'signed', 'running', 'anti']
export const N_MIN = 1
export const N_MAX = 60
export const END_MIN = 1
export const END_MAX = 3.2
export const C_MAX = 10
/** One second of the race on screen, ms. */
const SECOND = 320
const clamp = (v: number, min: number, max: number) => Math.max(min, Math.min(max, v))
const tenth = (v: number) => Math.round(v * 10) / 10

export class IntegralModel implements LessonModel<Reply> {
  scene: Scene = $state(START)
  guessed = $state(false)
  /** Seconds of the race shown so far. */
  readonly play = new Play()
  n = $state(3)
  /** Right edge of the walk. */
  b = $state(1)
  /** Right edge of the running area, and how far it has ever been. */
  x = $state(0.5)
  reached = $state(0.5)
  /** Right edge of the area under 3t², and the constant added to t³. */
  end = $state(1.6)
  c = $state(0)
  done = $state(false)
  touched = $state(false)

  readonly sums = $derived(sums(this.n))

  show(scene: string) {
    if (scene === this.scene || !SCENES.includes(scene)) return
    this.scene = scene as Scene
    this.play.stop()
    this.play.at = this.guessed ? RACE : 0
    this.n = 3
    this.b = 1
    this.x = 0.5
    this.reached = 0.5
    this.end = 1.6
    this.c = 0
    this.done = false
    this.touched = false
  }

  guess(option: Reply = 'even') {
    this.guessed = true
    this.play.start(RACE, () => SECOND)
    return { reply: option }
  }

  cut(n: number) {
    this.touched = true
    this.n = clamp(Math.round(n), N_MIN, N_MAX)
  }

  /** The number of strips was left at a value: the fewest that reach the gap counts. */
  settleCut() {
    if (this.n === FEWEST) this.done = true
  }

  /** Moves the right edge of the walk; it counts once the learner lets go. */
  edge(b: number) {
    this.touched = true
    this.b = clamp(tenth(b), 0, SPAN)
  }

  settleEdge() {
    if (Math.abs(place(this.b) - BEHIND) < 1e-9) this.done = true
  }

  run(x: number) {
    this.touched = true
    this.x = clamp(tenth(x), 0, SPAN)
    this.reached = Math.max(this.reached, this.x)
  }

  settleRun() {
    if (Math.abs(walk(this.x) - FALL) < 1e-9) this.done = true
  }

  stretch(end: number) {
    this.touched = true
    this.end = clamp(tenth(end), END_MIN, END_MAX)
  }

  settleStretch() {
    if (Math.abs(cube(this.end) - cube(FROM) - AREA_ASKED) < 1e-9) this.done = true
  }

  lift(c: number) {
    this.touched = true
    this.c = clamp(Math.round(c), 0, C_MAX)
  }

  stop() {
    this.play.stop()
  }
}
