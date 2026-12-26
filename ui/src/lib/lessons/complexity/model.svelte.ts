// State of the complexity model: the length of a list in each of its pictures, the place of a
// sought name, the rounds of a sort, and the square of the opening.
import { Glide } from '../kit/motion.svelte'
import { START, type LessonModel } from '../types'
import { halves, hundredfold, looks, pairs, squared } from './math'

export type Section = 'row' | 'pairs' | 'halve' | 'fade' | 'sort'
export type Reply = 'two' | 'four' | 'depends'
type Scene = Section | typeof START

/** The longest list of the first three pictures. */
export const LONGEST = 20
export const SHORTEST = 2
export const ROUNDS_MIN = 2
export const ROUNDS_MAX = 6
/** The slider of the two programs runs over powers of ten: 10 to 10 000 names. */
export const POWER_MIN = 1
export const POWER_MAX = 4

const clamp = (v: number, min: number, max: number) => Math.max(min, Math.min(max, v))

export class ComplexityModel implements LessonModel<Reply> {
  scene: Scene = $state(START)
  /** Names in the row, the square or the sorted list. */
  n = $state(8)
  /** Where the sought name stands, from 1. */
  at = $state(3)
  /** Length of the list of the two programs, as a power of ten. */
  power = $state(1.5)
  /** The sorted row holds 2^k names. */
  k = $state(3)
  /** Rounds of merging done. */
  round = $state(0)
  done = $state(false)
  touched = $state(false)
  /** 0: the square of 1000 names. 1: of 2000, four of the first. */
  readonly grown = new Glide(0)
  #guessed = $state(false)
  /** The learner has seen a list that four halvings are not enough for. */
  #beyond = false

  readonly guessed = $derived(this.#guessed)
  readonly looks = $derived(looks(this.n, this.at))
  readonly pairs = $derived(pairs(this.n))
  readonly halves = $derived(halves(this.n))
  readonly long = $derived(Math.round(10 ** this.power))
  readonly hundredfold = $derived(hundredfold(this.long))
  readonly squared = $derived(squared(this.long))
  readonly size = $derived(2 ** this.k)
  readonly moves = $derived(this.size * this.round)

  show(scene: string) {
    if (scene === this.scene || ![START, 'row', 'pairs', 'halve', 'fade', 'sort'].includes(scene)) return
    this.scene = scene as Scene
    this.n = 8
    this.at = 3
    this.power = 1.5
    this.k = 3
    this.round = 0
    this.done = false
    this.touched = false
    this.#beyond = false
    this.grown.set(this.#guessed ? 1 : 0)
  }

  guess(option: Reply = 'depends') {
    this.#guessed = true
    this.grown.to(1, 1200)
    return { reply: option }
  }

  /** The list is made longer or shorter. */
  resize(n: number) {
    this.touched = true
    this.n = clamp(Math.round(n), SHORTEST, LONGEST)
    this.at = Math.min(this.at, this.n)
    if (this.n > 16) this.#beyond = true
    this.#check()
  }

  /** The sought name is moved. */
  hide(at: number) {
    this.touched = true
    this.at = clamp(Math.round(at), 1, this.n)
    this.#check()
  }

  stretch(power: number) {
    this.touched = true
    this.power = clamp(power, POWER_MIN, POWER_MAX)
    this.#check()
  }

  /** One round of merging more; after the last one the row is mixed again. */
  merge() {
    this.touched = true
    this.round = this.round < this.k ? this.round + 1 : 0
    this.#check()
  }

  /** The sorted row becomes twice as long (1) or half as long (-1). */
  double(by: 1 | -1) {
    const k = clamp(this.k + by, ROUNDS_MIN, ROUNDS_MAX)
    if (k === this.k) return
    this.touched = true
    this.k = k
    this.round = 0
  }

  #check() {
    const met = {
      [START]: false,
      // The worst search of 8 names, doubled.
      row: this.n === 16 && this.at === 16,
      // Twice the 8 names: the 120 comparisons the done line names.
      pairs: this.n === 16,
      halve: this.#beyond && this.n === 16,
      fade: Math.abs(this.squared / this.hundredfold - 10) <= 0.3,
      sort: this.k === 5 && this.round === 5,
    }[this.scene]
    if (met) this.done = true
  }

  stop() {
    this.grown.stop()
  }
}
