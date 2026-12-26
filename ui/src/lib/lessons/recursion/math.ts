// What the models of the lesson compute: moves of a tower, the run of a function that calls
// itself, a tree of folders and the tree of calls for Fibonacci numbers. Pure; the numbers of
// the tasks are worked out apart (checks.ts).

/** The fewest moves of a tower of n rings. */
export const fewest = (rings: number): number => (rings <= 1 ? rings : 2 * fewest(rings - 1) + 1)

/** Rings by peg, the bottom one first; a ring is its size. */
export type Pegs = readonly (readonly number[])[]

export const tower = (rings: number): Pegs => [Array.from({ length: rings }, (_, i) => rings - i), [], []]

/** The pegs after the top ring of `from` goes to `to`; null when the rule forbids it. */
export function moved(pegs: Pegs, from: number, to: number): Pegs | null {
  const ring = pegs[from].at(-1)
  const under = pegs[to].at(-1)
  if (ring === undefined || (under !== undefined && under < ring)) return null
  return pegs.map((peg, i) => (i === from ? peg.slice(0, -1) : i === to ? [...peg, ring] : peg))
}

// ------------------------------------------------------------------ a function that calls itself

/** `after`: written by the line below the inner call. */
export type Event = { kind: 'call' | 'stop' | 'return'; n: number } | { kind: 'write'; n: number; after: boolean }

export interface Program {
  start: number
  /** The inner call is made with n − step. */
  step: number
  /** A line that writes n before the inner call, and one after it. */
  before: boolean
  after: boolean
}

/** The room for calls of the model: one more call and it is full. */
export const DEPTH = 6

/** Everything that happens, in order. A run that misses the stop ends when the room is full. */
export function run({ start, step, before, after }: Program): { events: Event[]; full: boolean } {
  const events: Event[] = []
  let full = false
  function call(n: number, depth: number) {
    if (depth >= DEPTH) {
      full = true
      return
    }
    events.push({ kind: 'call', n })
    if (n === 0) {
      events.push({ kind: 'stop', n })
    } else {
      if (before) events.push({ kind: 'write', n, after: false })
      call(n - step, depth + 1)
      if (full) return
      if (after) events.push({ kind: 'write', n, after: true })
    }
    events.push({ kind: 'return', n })
  }
  call(start, 0)
  return { events, full }
}

/** The calls that wait and what has been written, after the first `count` events. */
export function at(events: readonly Event[], count: number): { waiting: number[]; written: number[]; last: Event | null } {
  const waiting: number[] = []
  const written: number[] = []
  for (const e of events.slice(0, count)) {
    if (e.kind === 'call') waiting.push(e.n)
    else if (e.kind === 'return') waiting.pop()
    else if (e.kind === 'write') written.push(e.n)
  }
  return { waiting, written, last: count > 0 ? events[count - 1] : null }
}

// ------------------------------------------------------------------ folders inside folders

export type FolderId = 'root' | 'music' | 'old' | 'photos' | 'summer' | 'sea' | 'docs'

export interface Folder {
  id: FolderId
  files: number
  inside: readonly Folder[]
}

const folder = (id: FolderId, files: number, ...inside: Folder[]): Folder => ({ id, files, inside })

export const TREE: Folder = folder('root', 2, folder('music', 3, folder('old', 4)), folder('photos', 1, folder('summer', 5, folder('sea', 2))), folder('docs', 3))

export interface Row {
  folder: Folder
  depth: number
  open: boolean
  /** The number of files on all levels, once everything below has answered. */
  total: number | null
}

function total(f: Folder, open: ReadonlySet<FolderId>): number | null {
  if (!open.has(f.id)) return null
  let sum = f.files
  for (const child of f.inside) {
    const n = total(child, open)
    if (n === null) return null
    sum += n
  }
  return sum
}

/** The folders that are seen: the top one and everything inside an open one. */
export function rows(open: ReadonlySet<FolderId>, f: Folder = TREE, depth = 0): Row[] {
  const own = { folder: f, depth, open: open.has(f.id), total: total(f, open) }
  return own.open ? [own, ...f.inside.flatMap((child) => rows(open, child, depth + 1))] : [own]
}

// ------------------------------------------------------------------ Fibonacci

export interface Node {
  n: number
  depth: number
  /** Place across the tree, in leaves from the left. */
  x: number
  parent: number | null
  /** Answered at once from an earlier call. */
  remembered: boolean
}

/** One node for every call of fib(n), in the order of the calls. */
export function calls(n: number, memory: boolean): Node[] {
  const nodes: Node[] = []
  const known = new Set<number>()
  let leaves = 0
  function call(k: number, depth: number, parent: number | null): number {
    const i = nodes.length
    const remembered = memory && known.has(k)
    nodes.push({ n: k, depth, x: 0, parent, remembered })
    if (k < 2 || remembered) nodes[i].x = leaves++
    else {
      const a = call(k - 1, depth + 1, i)
      const b = call(k - 2, depth + 1, i)
      nodes[i].x = (nodes[a].x + nodes[b].x) / 2
    }
    known.add(k)
    return i
  }
  call(n, 0, null)
  return nodes
}
