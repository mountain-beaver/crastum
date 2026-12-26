// State of the recursion model: a tower moved by hand, folders opened one by one, a function
// that calls itself run step by step, and the tree of calls for Fibonacci numbers.
import { Play } from '../kit/motion.svelte'
import { START, type LessonModel } from '../types'
import { at, calls, fewest, moved, rows, run, tower, type FolderId, type Pegs, type Program } from './math'

export type Section = 'tower' | 'folders' | 'stop' | 'back' | 'memo'
export type Reply = 'few' | 'hundred' | 'thousand'
type Scene = Section | typeof START

export const RINGS_MIN = 2
export const RINGS_MAX = 5
export const FROM_MIN = 0
export const FROM_MAX = 5
export const FIB_MIN = 2
export const FIB_MAX = 6
/** The folder of the goal and what lies inside it. */
const ASKED: readonly FolderId[] = ['photos', 'summer', 'sea']
const PACE = 650

const PROGRAM: Readonly<Record<'stop' | 'back', Program>> = {
  stop: { start: 4, step: 2, before: false, after: false },
  back: { start: 3, step: 1, before: true, after: false },
}

const clamp = (v: number, min: number, max: number) => Math.max(min, Math.min(max, v))

export class RecursionModel implements LessonModel<Reply> {
  scene: Scene = $state(START)
  done = $state(false)
  guessed = $state(false)

  rings = $state(3)
  pegs: Pegs = $state.raw(tower(3))
  /** The peg whose top ring is lifted. */
  held: number | null = $state(null)
  moves = $state(0)
  /** The last move tried was against the rule. */
  refused = $state(false)

  open: ReadonlySet<FolderId> = $state.raw(new Set<FolderId>(['root']))

  program: Program = $state.raw(PROGRAM.stop)
  readonly play = new Play()

  n = $state(5)
  memory = $state(false)
  /** The value of n whose calls are marked in the tree. */
  marked = $state(3)

  readonly least = $derived(fewest(this.rings))
  readonly solved = $derived(this.pegs[2].length === this.rings)
  readonly rows = $derived(rows(this.open))
  readonly traced = $derived(run(this.program))
  /** Events that have happened. */
  readonly step = $derived(Math.min(this.traced.events.length, Math.floor(this.play.at + 1e-6)))
  readonly now = $derived(at(this.traced.events, this.step))
  readonly ended = $derived(this.step === this.traced.events.length)
  readonly tree = $derived(calls(this.n, this.memory))
  readonly times = $derived(this.tree.filter((node) => node.n === this.marked).length)

  show(scene: string) {
    if (scene === this.scene || ![START, 'tower', 'folders', 'stop', 'back', 'memo'].includes(scene)) return
    this.scene = scene as Scene
    this.done = false
    this.rings = 3
    this.restack()
    this.close()
    this.play.stop()
    this.play.at = 0
    if (scene === 'stop' || scene === 'back') this.program = PROGRAM[scene]
    this.n = 5
    this.memory = false
    this.marked = 3
  }

  guess(option: Reply = 'few') {
    this.guessed = true
    return { reply: option }
  }

  // ---------------------------------------------------------------- the tower

  restack() {
    this.pegs = tower(this.rings)
    this.held = null
    this.moves = 0
    this.refused = false
  }

  addRings(by: number) {
    this.rings = clamp(this.rings + by, RINGS_MIN, RINGS_MAX)
    this.restack()
  }

  /** Lifts the top ring of a peg, or puts the lifted one there. */
  peg(i: number) {
    this.refused = false
    if (this.held === null) {
      if (this.pegs[i].length) this.held = i
      return
    }
    if (this.held === i) {
      this.held = null
      return
    }
    const next = moved(this.pegs, this.held, i)
    if (!next) {
      this.refused = true
      return
    }
    this.pegs = next
    this.held = null
    this.moves++
    if (this.scene === 'tower' && this.rings === 3 && this.solved && this.moves === this.least) this.done = true
  }

  // ---------------------------------------------------------------- the folders

  openFolder(id: FolderId) {
    this.open = new Set([...this.open, id])
    const asked = this.rows.find((r) => r.folder.id === 'photos')
    const only = [...this.open].every((f) => f === 'root' || ASKED.includes(f))
    if (this.scene === 'folders' && only && asked?.total != null) this.done = true
  }

  close() {
    this.open = new Set<FolderId>(['root'])
  }

  // ---------------------------------------------------------------- the calls

  edit(change: Partial<Program>) {
    this.play.stop()
    this.play.at = 0
    this.program = { ...this.program, ...change, start: clamp(change.start ?? this.program.start, FROM_MIN, FROM_MAX) }
  }

  /** One event more; after the last one the run starts again. */
  next() {
    this.play.stop()
    this.play.at = this.ended ? 0 : this.step + 1
    this.#check()
  }

  runAll() {
    const from = this.ended ? 0 : this.step
    this.play.start(this.traced.events.length, () => PACE, from)
    // Without motion the run is over already; otherwise the drawing calls `finish` at its end.
    this.finish()
  }

  /** The goal is judged only once the last event is on the screen. */
  finish() {
    if (!this.play.running) this.#check()
  }

  #check() {
    if (!this.ended) return
    const { events, full } = this.traced
    if (this.scene === 'stop' && full) this.done = true
    const written = at(events, events.length).written
    if (this.scene === 'back' && written.join() === '1,2,3') this.done = true
  }

  // ---------------------------------------------------------------- Fibonacci

  setN(n: number) {
    this.n = clamp(n, FIB_MIN, FIB_MAX)
    this.marked = Math.min(this.marked, this.n)
    this.#checkMemo()
  }

  remember(memory: boolean) {
    this.memory = memory
    this.#checkMemo()
  }

  mark(n: number) {
    this.marked = clamp(n, 0, this.n)
  }

  #checkMemo() {
    if (this.scene === 'memo' && this.memory && this.n === 6) this.done = true
  }

  stop() {
    this.play.stop()
  }
}
