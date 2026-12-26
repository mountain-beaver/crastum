// State of the model of eigenvectors: twelve arrows moved again and again, one arrow turned in
// search of a kept line, a number tried until the plane goes flat, and a turn.
import { Glide, Play } from '../kit/motion.svelte'
import { START, type LessonModel } from '../types'
import { apply, clamp, det, snap } from '../vectors/plane'
import { direction, REPEATED, ROOTS, SEARCHED, SEARCHED_LINES, shifted, stretchOf, towards, turnBetween, WEAK } from './math'

export type Section = 'find' | 'compute' | 'repeat' | 'turn'
export type Reply = 'own' | 'gather' | 'spin'
type Scene = Section | typeof START

const SCENES: readonly string[] = [START, 'find', 'compute', 'repeat', 'turn']
/** Moves shown in the opening, and the time of one, ms. */
export const OPENING = 5
const MOVE = 700
export const MOST = 6
export const STEP = 5
export const LAMBDA_MAX = 4
const AT_START = { find: 0, repeat: 10, probe: 20, turn: 90 }
const wrap = (degrees: number) => ((snap(degrees, STEP) % 360) + 360) % 360

export class EigenModel implements LessonModel<Reply> {
  scene: Scene = $state(START)
  guessed = $state(false)
  readonly play = new Play()
  /** Where the arrow of the search points, degrees. */
  angle = $state(AT_START.find)
  /** Kept lines already found, as angles below 180. */
  lines: readonly number[] = $state.raw([])
  lambda = $state(0)
  roots: readonly number[] = $state.raw([])
  /** Where the repeated arrow begins, and how often it was moved. */
  from = $state(AT_START.repeat)
  count = $state(0)
  readonly moved = new Glide(0)
  /** The turn of the last section and the arrow it is tried on. */
  turn = $state(AT_START.turn)
  probe = $state(AT_START.probe)
  done = $state(false)
  touched = $state(false)

  readonly v = $derived(towards(this.angle))
  readonly image = $derived(apply(SEARCHED, this.v))
  readonly stretched = $derived(stretchOf(SEARCHED, this.v))
  readonly flat = $derived(shifted(REPEATED, this.lambda))
  readonly determinant = $derived(snap(det(this.flat), 0.01))
  /** How far the arrow still is from the strong line, degrees. */
  readonly off = $derived.by(() => {
    const at = direction(this.from, this.count)
    const away = Math.abs(turnBetween(towards(45), at))
    return Math.min(away, 180 - away)
  })

  show(scene: string) {
    if (scene === this.scene || !SCENES.includes(scene)) return
    this.scene = scene as Scene
    this.play.stop()
    this.play.at = this.guessed ? OPENING : 0
    this.angle = AT_START.find
    this.lines = []
    this.lambda = 0
    this.roots = []
    this.from = AT_START.repeat
    this.count = 0
    this.moved.set(0)
    this.turn = AT_START.turn
    this.probe = AT_START.probe
    this.done = false
    this.touched = false
  }

  guess(option: Reply = 'own') {
    this.guessed = true
    this.play.start(OPENING, () => MOVE)
    return { reply: option }
  }

  search(degrees: number) {
    this.touched = true
    this.angle = wrap(degrees)
    const line = this.angle % 180
    if ((SEARCHED_LINES as readonly number[]).includes(line) && !this.lines.includes(line)) this.lines = [...this.lines, line]
    if (this.lines.length === SEARCHED_LINES.length) this.done = true
  }

  tryNumber(lambda: number) {
    this.touched = true
    this.lambda = clamp(snap(lambda, 0.1), 0, LAMBDA_MAX)
    if ((ROOTS as readonly number[]).includes(this.lambda) && !this.roots.includes(this.lambda)) this.roots = [...this.roots, this.lambda]
    if (this.roots.length === ROOTS.length) this.done = true
  }

  begin(degrees: number) {
    this.touched = true
    this.from = wrap(degrees)
    this.count = 0
    this.moved.set(0)
  }

  /** One more move; after the last one the arrow goes back to its beginning. */
  again() {
    this.touched = true
    if (this.count >= MOST) {
      this.count = 0
      this.moved.set(0)
      return
    }
    this.count += 1
    this.moved.to(this.count)
    if (this.count >= 3 && this.from % 180 === WEAK) this.done = true
  }

  rotate(degrees: number) {
    this.touched = true
    this.turn = clamp(snap(degrees, 15), 0, 360)
    if (this.turn === 180) this.done = true
  }

  aim(degrees: number) {
    this.touched = true
    this.probe = wrap(degrees)
  }

  stop() {
    this.play.stop()
    this.moved.stop()
  }
}
