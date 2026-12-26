// State of the hash table model: one table that the learner fills by hand, crowds, doubles and
// breaks with keys that fit its rule badly.
import { Play } from '../kit/motion.svelte'
import { START, type LessonModel } from '../types'
import { average, BY_HAND, cellOf, chains, longest, looks, movedKeys, OPENING, SEQUENCE, SOUGHT, TWELVES } from './math'

export type Section = 'place' | 'collide' | 'grow' | 'rule'
export type Reply = 'twenty' | 'ten' | 'one'
type Scene = Section | typeof START
/** Why the button that adds a key cannot add the chosen one. */
export type Blocked = 'there' | 'chain' | 'table' | null

export const KEY_MIN = 1
export const KEY_MAX = 99
export const CHAIN_ROOM = 6
export const TABLE_ROOM = 14
export const CELLS_FIRST = 4
export const CELLS_MOST = 16
export const FEW_MIN = 6
export const FEW_MAX = 12
/** The size of the goal: the keys of the last section take only two of its cells. */
const CROWDED = 8
const STARTING_DRAFT = 37
const PACE = 420

const clamp = (v: number, min: number, max: number) => Math.max(min, Math.min(max, v))

export class HashModel implements LessonModel<Reply> {
  scene: Scene = $state(START)
  done = $state(false)
  guessed = $state(false)
  cells = $state(16)
  keys: readonly number[] = $state.raw(OPENING)
  /** The cell that was tapped against the rule. */
  refused: number | null = $state(null)
  /** The key the slider offers. */
  draft = $state(STARTING_DRAFT)
  /** The key whose place was worked out last. */
  last: number | null = $state(null)
  /** The key that is searched for. */
  sought: number | null = $state(null)
  /** Keys that changed their cell at the last doubling; null before one. */
  moved: ReadonlySet<number> | null = $state.raw(null)
  /** The walk along the chain of the sought key. */
  readonly walk = new Play()
  /** A search took two looks on average at some time. */
  #crowded = false

  readonly chains = $derived(chains(this.keys, this.cells))
  readonly average = $derived(average(this.keys, this.cells))
  readonly longest = $derived(longest(this.keys, this.cells))
  /** The key waiting to be put in by hand. */
  readonly waiting = $derived(this.scene === 'place' ? (BY_HAND[this.keys.length] ?? null) : null)
  readonly cost = $derived(this.sought === null ? 0 : looks(this.keys, this.cells, this.sought))
  /** Looks already made on the way to the sought key. */
  readonly walked = $derived(Math.min(this.cost, Math.floor(this.walk.at + 1e-6)))
  readonly blocked: Blocked = $derived.by(() => {
    if (this.keys.includes(this.draft)) return 'there'
    if (this.keys.length >= TABLE_ROOM) return 'table'
    return this.chains[cellOf(this.draft, this.cells)].length >= CHAIN_ROOM ? 'chain' : null
  })
  readonly more = $derived(this.keys.length < SEQUENCE.length)
  readonly wider = $derived(this.cells < CELLS_MOST)

  show(scene: string) {
    if (scene === this.scene || ![START, 'place', 'collide', 'grow', 'rule'].includes(scene)) return
    this.scene = scene as Scene
    this.done = false
    this.#reset()
  }

  /** The table of the present scene as it begins. */
  #reset() {
    this.walk.stop()
    this.walk.at = 0
    this.refused = null
    this.draft = STARTING_DRAFT
    this.last = null
    this.sought = null
    this.moved = null
    this.#crowded = false
    const tables: Record<Scene, readonly [cells: number, keys: readonly number[]]> = {
      [START]: [16, OPENING],
      place: [8, []],
      collide: [8, BY_HAND],
      grow: [CELLS_FIRST, SEQUENCE.slice(0, CELLS_FIRST)],
      rule: [FEW_MAX, TWELVES],
    }
    ;[this.cells, this.keys] = tables[this.scene]
    if (this.scene === START && this.guessed) this.find(SOUGHT)
  }

  restart() {
    this.#reset()
  }

  guess(option: Reply = 'one') {
    this.guessed = true
    this.find(SOUGHT)
    return { reply: option }
  }

  /** A search: the cell is worked out, then its chain is walked. */
  find(key: number) {
    if (!this.keys.includes(key)) return
    this.last = key
    this.sought = key
    this.walk.start(looks(this.keys, this.cells, key), () => PACE)
  }

  /** The waiting key is put into a cell; only the one the rule names takes it. */
  drop(cell: number) {
    const key = this.waiting
    if (key === null) return
    if (cellOf(key, this.cells) !== cell) {
      this.refused = cell
      return
    }
    this.refused = null
    this.last = key
    this.keys = [...this.keys, key]
    if (this.keys.length === BY_HAND.length) this.done = true
  }

  choose(key: number) {
    this.draft = clamp(Math.round(key), KEY_MIN, KEY_MAX)
  }

  /** The chosen key goes where the rule sends it. */
  put() {
    if (this.blocked) return
    this.#forget()
    this.keys = [...this.keys, this.draft]
    this.last = this.draft
    if (this.scene === 'collide' && this.longest >= 3) this.done = true
  }

  #forget() {
    this.walk.stop()
    this.sought = null
    this.moved = null
  }

  /** The next key of the growing table. */
  add() {
    if (!this.more) return
    this.#forget()
    const key = SEQUENCE[this.keys.length]
    this.keys = [...this.keys, key]
    this.last = key
    if (this.average >= 2) this.#crowded = true
  }

  /** Twice as many cells: every key is placed anew. */
  double() {
    if (!this.wider) return
    const moved = movedKeys(this.keys, this.cells, this.cells * 2)
    this.#forget()
    this.last = null
    this.cells *= 2
    this.moved = new Set(moved)
    if (this.scene === 'grow' && this.#crowded && this.average <= 1.5) this.done = true
  }

  resize(cells: number) {
    this.#forget()
    this.last = null
    this.cells = clamp(Math.round(cells), FEW_MIN, FEW_MAX)
  }

  /** The size is let go: only a size that was chosen reaches the goal, not one that was passed. */
  rest() {
    if (this.scene === 'rule' && this.cells < CROWDED && this.longest === 1) this.done = true
  }

  stop() {
    this.walk.stop()
  }
}
