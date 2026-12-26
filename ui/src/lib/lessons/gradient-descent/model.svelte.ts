// State of the gradient descent model: where the knob stands, the step size, and the run being played.
import { Glide, mix, Morph, Play } from '../kit/motion.svelte'
import { num } from '../kit/format'
import { START, type LessonModel } from '../types'
import { BOWL, descend, descendMap, isStraight, MAP_X, MAP_Y, ravineSlope, VALLEY, VALLEYS, type Loss } from './math'

export type Section = 'rule' | 'size' | 'map' | 'valleys'
export type Reply = 'left' | 'right' | 'unknown'
type Scene = Section | typeof START

const LOSS: Readonly<Record<Scene, Loss>> = { [START]: VALLEYS, rule: VALLEY, size: BOWL, map: BOWL, valleys: VALLEYS }
/** Where each scene begins and with which step size. */
const BEGIN: Readonly<Record<Scene, { w: number; eta: number }>> = {
  [START]: { w: 0.62, eta: 0.14 },
  rule: { w: -2.4, eta: 0.6 },
  size: { w: -2.6, eta: 0.1 },
  map: { w: 0, eta: 0.21 },
  valleys: { w: 2.6, eta: 0.14 },
}
export const ETA_MAX = 1.2
export const ETA_MAP_MAX = 0.24
const clamp = (v: number, min: number, max: number) => Math.max(min, Math.min(max, v))
const round = (v: number, step: number) => Math.round(v / step) * step

export class DescentModel implements LessonModel<Reply> {
  scene: Scene = $state(START)
  /** Where the run starts: the point the learner drags. */
  w = $state(BEGIN[START].w)
  a = $state(-3.4)
  b = $state(1.8)
  eta = $state(BEGIN[START].eta)
  path: readonly number[] = $state.raw([])
  trail: readonly (readonly [number, number])[] = $state.raw([])
  done = $state(false)
  /** The learner has moved something in this scene. */
  touched = $state(false)
  readonly play = new Play()
  readonly curve = new Morph(VALLEYS)
  /** 1: only the ground around the feet is visible. 0: everything is. */
  readonly fog = new Glide(1)
  #guessed = false

  readonly loss = $derived(LOSS[this.scene])
  readonly ran = $derived(this.path.length > 1 || this.trail.length > 1)
  /** Steps taken so far in the run. */
  readonly step = $derived(Math.floor(this.play.at + 1e-6))
  /** Where the knob is at this moment of the run. */
  readonly here = $derived.by(() => {
    if (this.path.length < 2) return this.w
    const i = Math.min(this.step, this.path.length - 2)
    return mix(this.path[i], this.path[i + 1], Math.min(1, this.play.at - i))
  })
  /** The slope the present step was made of. */
  readonly slope = $derived(this.loss.slope(this.play.running ? this.path[Math.min(this.step, this.path.length - 1)] : this.here))
  readonly next = $derived(this.here - this.eta * this.loss.slope(this.here))
  /** Thrown out of the valley. In the other scenes a run always ends on the ground. */
  readonly escaped = $derived(this.scene === 'size' && !this.play.running && this.path.length > 1 && Math.abs(this.path[this.path.length - 1]) > Math.abs(this.path[0]) * 1.4)

  /** The point on the map at this moment of the run. */
  readonly spot = $derived.by((): readonly [number, number] => {
    if (this.trail.length < 2) return [this.a, this.b]
    const i = Math.min(this.step, this.trail.length - 2)
    const u = Math.min(1, this.play.at - i)
    return [mix(this.trail[i][0], this.trail[i + 1][0], u), mix(this.trail[i][1], this.trail[i + 1][1], u)]
  })

  show(scene: string) {
    if (scene === this.scene || !Object.hasOwn(BEGIN, scene)) return
    this.scene = scene as Scene
    this.w = BEGIN[this.scene].w
    this.eta = BEGIN[this.scene].eta
    this.a = -3.4
    this.b = 1.8
    this.touched = false
    this.clear()
    this.curve.to(this.loss)
    if (scene !== START) this.fog.to(0)
    else if (!this.#guessed) this.fog.to(1)
  }

  clear() {
    this.play.stop()
    this.play.at = 0
    this.path = []
    this.trail = []
    this.done = false
  }

  guess(option: Reply = 'unknown') {
    this.#guessed = true
    this.fog.to(0, 1400)
    return { reply: option }
  }

  // ---------------------------------------------------------------- one knob

  drag(w: number) {
    this.clear()
    this.touched = true
    this.w = clamp(w, -3.1, 3.1)
  }

  nudge(by: number) {
    this.drag(round(this.here + by * 0.1, 0.1))
  }

  /** One step of the rule, from where the knob stands. */
  stepOnce() {
    if (this.play.running) this.play.at = this.path.length - 1
    this.play.stop()
    const from = this.path.length ? this.path[this.path.length - 1] : this.w
    const path = [...(this.path.length ? this.path : [this.w]), from - this.eta * this.loss.slope(from)]
    this.touched = true
    this.path = path
    this.play.start(path.length - 1, () => 420, path.length - 2)
    const last = path[path.length - 1]
    if (Math.abs(this.loss.slope(last)) < 0.07 && path.length > 2) this.done = true
  }

  setEta(eta: number) {
    this.clear()
    this.touched = true
    this.eta = eta
  }

  /** Lets go: the rule is repeated until the knob stands still or is gone. */
  run() {
    this.clear()
    this.touched = true
    if (this.scene === 'map') return this.#runMap()
    this.path = descend(this.loss, this.w, this.eta)
    this.play.start(this.path.length - 1, (i) => (i < 4 ? 380 : 130))
    const end = this.path[this.path.length - 1]
    if (this.scene === 'size') this.done = Math.abs(end) > Math.abs(this.w) * 1.4
    else if (this.scene === 'valleys') this.done = end < -1
  }

  // ---------------------------------------------------------------- two knobs

  dragMap(a: number, b: number) {
    this.clear()
    this.touched = true
    this.a = clamp(a, MAP_X[0] + 0.3, MAP_X[1] - 0.3)
    this.b = clamp(b, MAP_Y[0] + 0.2, MAP_Y[1] - 0.2)
    // The axes of the ravine catch a finger that is close.
    if (Math.abs(this.b) < 0.07) this.b = 0
    if (Math.abs(this.a) < 0.07) this.a = 0
  }

  nudgeMap(da: number, db: number) {
    this.dragMap(round(this.a + da * 0.2, 0.2), round(this.b + db * 0.1, 0.1))
  }

  #runMap() {
    this.trail = descendMap(this.a, this.b, this.eta)
    this.play.start(this.trail.length - 1, (i) => (i < 5 ? 300 : 90))
    const [ea, eb] = this.trail[this.trail.length - 1]
    this.done = Math.hypot(this.a, this.b) > 1 && Math.hypot(ea, eb) < 0.3 && isStraight(this.trail)
  }

  /** The two slopes under the point. */
  readonly gradient = $derived(ravineSlope(...this.spot))

  stop() {
    this.play.stop()
    this.curve.stop()
    this.fog.stop()
  }

  /** The place in words, for the handle. */
  readonly place = $derived(num(this.here, 1))
}
