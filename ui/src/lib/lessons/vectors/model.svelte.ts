// State of the model of arrows: the crossing that is played, and one arrow per section that the
// learner moves.
import { Play } from '../kit/motion.svelte'
import { START, type LessonModel } from '../types'
import { ALONG, BASE, CROSSING, FLAG, GIVEN, heading, STEP, WATER } from './math'
import { add, clamp, dot, norm, same, snap, times, type Vec } from './plane'

export type Section = 'step' | 'sum' | 'scale' | 'along'
export type Reply = 'longer' | 'same' | 'shorter'
type Scene = Section | typeof START

const SCENES: readonly string[] = [START, 'step', 'sum', 'scale', 'along']
const OWN: Vec = [2, -1]
const OTHER: Vec = [2, 3]
export const OWN_X = [-1, 8] as const
export const OWN_Y = [-2, 4] as const
export const K_MIN = -2
export const K_MAX = 2
export const B_X = [-4, 4] as const
export const B_Y = [-3, 4] as const
/** The engine is never turned along the river: its arrow keeps a part across. */
export const AIM_MAX = 4.5
/** One second of the crossing on screen, ms. */
const SECOND = 640

export class VectorModel implements LessonModel<Reply> {
  scene: Scene = $state(START)
  crossed = $state(false)
  /** Seconds of the crossing shown so far. */
  readonly play = new Play()
  /** The learner's own drawing of the given step. */
  own: Vec = $state.raw(OWN)
  /** Sideways part of the engine's arrow; the rest points across. */
  aim = $state(0)
  k = $state(1)
  other: Vec = $state.raw(OTHER)
  done = $state(false)
  touched = $state(false)

  readonly engine = $derived(heading(this.aim))
  readonly total = $derived(add(this.engine, WATER))
  readonly reach = $derived(add(BASE, times(this.k, STEP)))
  readonly product = $derived(dot(ALONG, this.other))
  /** The part of the other arrow that lies along the given one. */
  readonly shadow = $derived(times(this.product / dot(ALONG, ALONG), ALONG))

  show(scene: string) {
    if (scene === this.scene || !SCENES.includes(scene)) return
    this.scene = scene as Scene
    this.play.stop()
    this.play.at = this.crossed ? CROSSING : 0
    this.own = OWN
    this.aim = 0
    this.k = 1
    this.other = OTHER
    this.done = false
    this.touched = false
  }

  guess(option: Reply = 'same') {
    this.crossed = true
    this.play.start(CROSSING, () => SECOND)
    return { reply: option }
  }

  draw(v: Vec) {
    this.touched = true
    this.own = [clamp(snap(v[0], 1), ...OWN_X), clamp(snap(v[1], 1), ...OWN_Y)]
    if (same(this.own, GIVEN)) this.done = true
  }

  steer(x: number) {
    this.touched = true
    const to = clamp(x, -AIM_MAX, AIM_MAX)
    // Straight across catches a hand that is close.
    this.aim = Math.abs(to + WATER[0]) < 0.2 ? -WATER[0] : snap(to, 0.1)
    if (Math.abs(this.total[0]) < 1e-9) this.done = true
  }

  stretch(k: number) {
    this.touched = true
    this.k = clamp(snap(k, 0.5), K_MIN, K_MAX)
    if (same(this.reach, FLAG)) this.done = true
  }

  turnTo(v: Vec) {
    this.touched = true
    this.other = [clamp(snap(v[0], 1), ...B_X), clamp(snap(v[1], 1), ...B_Y)]
    // A short arrow gives a small number anyway: the right angle counts with a real one.
    if (this.product === 0 && norm(this.other) >= 2) this.done = true
  }

  stop() {
    this.play.stop()
  }
}
