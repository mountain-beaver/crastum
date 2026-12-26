// State of the graphs model: a walk over the bridges, the city drawn as a graph, a search with a
// queue or a stack, and a way along roads with minutes.
import { Glide } from '../kit/motion.svelte'
import { START, type LessonModel } from '../types'
import { begin, bendFor, CITY, degrees, joins, minutes, NET, nextOf, oddPoints, quickest, ROADS, SPARE, take, type Link, type ListKind, type Net, type Search } from './math'

export type Section = 'shape' | 'odd' | 'rings' | 'order' | 'length'
export type Reply = 'start' | 'long' | 'never'
type Scene = Section | typeof START
/** Why the last tap did nothing, or what it showed. */
export type Note = 'no-bridge' | 'none-here' | 'no-road' | 'not-next' | 'too-many' | 'circles' | null

/** Where a search starts and what it looks for. */
export const FROM = 0
export const SOUGHT = 8
export const END = 5
/** A search without marks is stopped here: it would not end by itself. */
export const TAKES = 18

const netOf = (scene: Scene): Net => (scene === 'rings' || scene === 'order' ? NET : scene === 'length' ? ROADS : CITY)
const count = (links: readonly Link[], a: number, b: number) => links.filter((l) => joins(l, a, b)).length

export class GraphModel implements LessonModel<Reply> {
  scene: Scene = $state(START)
  done = $state(false)
  guessed = $state(false)
  links: readonly Link[] = $state.raw(CITY.links)
  note: Note = $state(null)
  /** The walk over the bridges: where it stands and the lines it has used. */
  here: number | null = $state(null)
  used: readonly number[] = $state.raw([])
  /** Taps build and remove lines instead of walking. */
  building = $state(false)
  /** The first end of a line that is being made. */
  picked: number | null = $state(null)
  kind: ListKind = $state('queue')
  marks = $state(true)
  search: Search = $state.raw(begin(NET.points.length, FROM))
  way: readonly number[] = $state.raw([FROM])
  /** 1: the land of the city is seen; 0: only points and lines. */
  readonly land = new Glide(1)

  readonly net = $derived(netOf(this.scene))
  readonly degrees = $derived(degrees(this.links, this.net.points.length))
  readonly odd = $derived(oddPoints(this.links, this.net.points.length))
  readonly stuck = $derived(
    this.here !== null && this.used.length < this.links.length && !this.links.some((l, i) => !this.used.includes(i) && (l.a === this.here || l.b === this.here)),
  )
  readonly walked = $derived(this.links.length > 0 && this.used.length === this.links.length)
  readonly next = $derived(nextOf(this.search, this.kind))
  readonly over = $derived(this.search.list.length === 0 || this.search.taken.length >= TAKES)
  readonly time = $derived(minutes(this.links, this.way))

  show(scene: string) {
    if (scene === this.scene || ![START, 'shape', 'odd', 'rings', 'order', 'length'].includes(scene)) return
    this.scene = scene as Scene
    this.done = false
    this.building = false
    this.kind = scene === 'order' ? 'stack' : 'queue'
    this.marks = true
    this.links = scene === 'shape' ? [] : netOf(this.scene).links
    this.way = [FROM]
    this.land.to(scene === 'shape' || (scene === START && !this.guessed) ? 1 : 0)
    this.restart()
  }

  /** The walk and the search begin again; the lines stay. */
  restart() {
    this.note = null
    this.here = null
    this.used = []
    this.picked = null
    this.search = begin(NET.points.length, FROM)
    if (this.scene === 'length') this.way = [FROM]
  }

  guess(option: Reply = 'never') {
    this.guessed = true
    this.land.to(0, 1400)
    return { reply: option }
  }

  /** A tap on a point means what the present picture asks for. */
  tap(point: number) {
    this.note = null
    if (this.scene === 'shape') this.#draw(point)
    else if (this.scene === 'rings' || (this.scene === 'odd' && this.building)) this.#join(point)
    else if (this.scene === 'order') this.#takeByHand(point)
    else if (this.scene === 'length') this.#go(point)
    else this.#cross(point)
  }

  /** The two ends of a line, one tap each. */
  #pair(point: number): readonly [number, number] | null {
    if (this.picked === null || this.picked === point) {
      this.picked = this.picked === point ? null : point
      return null
    }
    const pair = [this.picked, point] as const
    this.picked = null
    return pair
  }

  /** The city as a graph: one line for every bridge between two lands. */
  #draw(point: number) {
    const pair = this.#pair(point)
    if (!pair) return
    const [a, b] = pair
    const bridges = CITY.links.filter((l) => joins(l, a, b))
    const drawn = count(this.links, a, b)
    if (drawn < bridges.length) this.links = [...this.links, bridges[drawn]]
    else {
      // One line too many takes this pair's lines away again.
      this.note = bridges.length ? 'too-many' : 'none-here'
      this.links = this.links.filter((l) => !joins(l, a, b))
    }
    if (this.links.length === CITY.links.length) this.done = true
  }

  /** A line between two points is added, or taken away when there is one (in the city, up to two). */
  #join(point: number) {
    const pair = this.#pair(point)
    if (!pair) return
    const [a, b] = pair
    const had = count(this.links, a, b)
    // The city takes one bridge more than stood there; the net takes one line between two points.
    const room = this.scene === 'odd' ? count(CITY.links, a, b) + 1 : 1
    if (had < room) this.links = this.#withLine(a, b)
    else {
      // Full: the taps take the lines of this pair away one at a time, then put them back.
      this.links = this.links.filter((l) => !joins(l, a, b))
    }
    this.here = null
    this.used = []
    this.search = begin(NET.points.length, FROM)
  }

  #withLine(a: number, b: number): Link[] {
    // A bridge or a line of the picture comes back to its own place.
    const missing = this.net.links.find((l) => joins(l, a, b) && !this.links.includes(l))
    const via = this.scene === 'odd' ? SPARE[`${Math.min(a, b)}-${Math.max(a, b)}`] : bendFor(this.net.points, a, b)
    return [...this.links, missing ?? { a, b, via }]
  }

  /** Takes a removed or an added line back: the city as it was. */
  restore() {
    this.links = this.scene === 'shape' ? [] : this.net.links
    this.restart()
  }

  build(on: boolean) {
    this.building = on
    this.restart()
  }

  #cross(point: number) {
    if (this.here === null) {
      this.here = point
      return
    }
    const i = this.links.findIndex((l, i) => !this.used.includes(i) && joins(l, this.here!, point))
    if (i < 0) {
      this.note = 'no-bridge'
      return
    }
    this.used = [...this.used, i]
    this.here = point
    // The seven bridges have to stand, and one more: taking bridges away is another task.
    const oneMore = this.links.length === CITY.links.length + 1 && CITY.links.every((l) => this.links.includes(l))
    if (this.scene === 'odd' && this.walked && oneMore) this.done = true
  }

  /** One step of the search. */
  step() {
    if (!this.over) this.#advance()
  }

  runAll() {
    while (!this.over) this.step()
  }

  #takeByHand(point: number) {
    if (this.over) return
    if (point !== this.next) {
      this.note = 'not-next'
      return
    }
    this.#advance()
  }

  #advance() {
    this.search = take(this.links, this.search, this.kind, this.marks)
    if (this.#again() !== null) this.note = 'circles'
    const added = this.links.length === NET.links.length + 1 && NET.links.every((l) => this.links.includes(l))
    if (this.scene === 'rings' && added && this.search.steps[SOUGHT] === 2) this.done = true
    const all = new Set(this.search.taken).size === NET.points.length
    if (this.scene === 'order' && this.kind === 'stack' && this.marks && all) this.done = true
  }

  /** The point just taken, when it had been taken before. */
  #again(): number | null {
    const last = this.search.taken.at(-1)!
    return this.search.taken.indexOf(last) < this.search.taken.length - 1 ? last : null
  }

  list(kind: ListKind) {
    this.kind = kind
    this.restart()
  }

  remember(marks: boolean) {
    this.marks = marks
    this.restart()
  }

  /** A way is made road by road; a tap on a point of it cuts the way there. */
  #go(point: number) {
    const at = this.way.indexOf(point)
    if (at >= 0) this.way = this.way.slice(0, at + 1)
    else if (count(this.links, this.way.at(-1)!, point) > 0) this.way = [...this.way, point]
    else this.note = 'no-road'
    if (this.way.at(-1) === END && this.time === quickest(this.links, FROM, END)) this.done = true
  }

  stop() {
    this.land.stop()
  }
}
