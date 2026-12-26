// State of the softmax model: the scores of four words, the temperature, and the words drawn.
import { Glide } from '../kit/motion.svelte'
import { START, type LessonModel } from '../types'
import { partAt, softmax, tally, throws } from './math'

export type Section = 'shares' | 'difference' | 'temperature' | 'draw'
export type Reply = 'even' | 'sharp' | 'same'
type Scene = Section | typeof START

const SCENES: readonly string[] = [START, 'shares', 'difference', 'temperature', 'draw']
/** The invented scores of the four words. */
export const BASE: readonly number[] = [3, 2, 1, 0]
export const LOW = -4
export const HIGH = 6
const STEP = 0.5
/** What every score gets in the opening, and the right end of the scale that then holds them. */
export const ADDED = 10
const WIDE = 14
export const TEMPERATURES: readonly number[] = [0.25, 0.5, 0.75, 1, 1.5, 2, 2.5, 3, 3.5, 4, 5, 6, 8, 10]
export const DRAWS = 100
/** How often the last word has to come out. */
export const WANTED = 15
const SEED = 20
const clamp = (v: number, min: number, max: number) => Math.max(min, Math.min(max, v))

export class SoftmaxModel implements LessonModel<Reply> {
  scene: Scene = $state(START)
  done = $state(false)
  touched = $state(false)
  scores: readonly number[] = $state.raw(BASE)
  t = $state(1)
  /** The points thrown on the whole bar, and how often each word came out. */
  points: readonly number[] = $state.raw([])
  counts: readonly number[] | null = $state.raw(null)
  /** The word that now ends the sentence. */
  taken: number | null = $state(null)
  guessed = $state(false)
  /** What has been added to every score, and where the scale ends. */
  readonly added = new Glide(0)
  readonly top = new Glide(HIGH)
  #round = 0

  readonly shown = $derived(this.scores.map((s) => s + this.added.value))
  readonly shares = $derived(softmax(this.scores, this.t))
  /** How many times the first share holds the second. */
  readonly ratio = $derived(this.shares[0] / this.shares[1])
  readonly canRaise = $derived(Math.max(...this.scores) < HIGH)
  readonly canLower = $derived(Math.min(...this.scores) > LOW)

  show(scene: string) {
    if (scene === this.scene || !SCENES.includes(scene)) return
    this.scene = scene as Scene
    this.done = false
    this.touched = false
    this.scores = BASE
    this.t = 1
    this.#forget()
    this.#round = 0
    const raised = scene === START && this.guessed
    this.added.set(raised ? ADDED : 0)
    this.top.set(raised ? WIDE : HIGH)
  }

  guess(option: Reply = 'same') {
    this.guessed = true
    this.top.to(WIDE)
    this.added.to(ADDED, 1600)
    return { reply: option }
  }

  setScore(i: number, value: number) {
    this.touched = true
    const to = clamp(Math.round(value / STEP) * STEP, LOW, HIGH)
    this.scores = this.scores.map((s, j) => (j === i ? to : s))
  }

  /** Let go of a score: only here it counts, not on the way. */
  settle() {
    this.judge()
  }

  /** All four move together, as far as the scale lets them. */
  shift(by: number) {
    const room = by > 0 ? Math.min(by, HIGH - Math.max(...this.scores)) : Math.max(by, LOW - Math.min(...this.scores))
    if (!room) return
    this.touched = true
    this.scores = this.scores.map((s) => s + room)
    this.judge()
  }

  setTemperature(t: number) {
    this.touched = true
    this.t = clamp(t, TEMPERATURES[0], TEMPERATURES[TEMPERATURES.length - 1])
    this.#forget()
    this.judge()
  }

  /** A hundred words drawn at random, each by its share; the last one ends the sentence. */
  draw() {
    this.points = throws(SEED + this.#round++, DRAWS)
    this.counts = tally(this.shares, this.points)
    this.taken = partAt(this.shares, this.points[DRAWS - 1])
    this.judge()
  }

  /** A hundred times the word with the largest share. */
  takeTop() {
    const best = this.shares.indexOf(Math.max(...this.shares))
    this.points = []
    this.counts = this.shares.map((_, i) => (i === best ? DRAWS : 0))
    this.taken = best
  }

  #forget() {
    this.points = []
    this.counts = null
    this.taken = null
  }

  private judge() {
    const s = this.scores
    const met =
      (this.scene === 'shares' && s.every((v) => v < 0 && v === s[0])) ||
      (this.scene === 'difference' && s[0] < 0 && s[1] < 0 && Math.abs(s[0] - s[1] - 2) < 1e-9) ||
      (this.scene === 'temperature' && this.t === 2 && same(this.shares, softmax(BASE))) ||
      (this.scene === 'draw' && this.points.length > 0 && (this.counts?.[s.length - 1] ?? 0) >= WANTED)
    if (met) this.done = true
  }

  stop() {
    this.added.stop()
    this.top.stop()
  }
}

const same = (a: readonly number[], b: readonly number[]) => a.every((v, i) => Math.abs(v - b[i]) < 1e-9)
