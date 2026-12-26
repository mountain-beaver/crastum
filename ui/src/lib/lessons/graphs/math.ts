// The graphs of the lesson and what is done with them: degrees, one step of a search with a queue
// or a stack, and the length of a way. Pure; the numbers of the tasks are worked out apart
// (checks.ts).

/** A place in a drawing, in parts of a hundred of its width and height. */
export interface Point {
  x: number
  y: number
}

export interface Link {
  a: number
  b: number
  /** A point the line bends through. */
  via?: readonly [number, number]
  /** Minutes along it. */
  length?: number
}

export interface Net {
  points: readonly Point[]
  links: readonly Link[]
}

/** The points are named A, B, C and so on. */
export const nameOf = (i: number): string => String.fromCharCode(65 + i)

/** Königsberg: the island A, the north bank B, the south bank C, the eastern land D. */
export const CITY: Net = {
  points: [{ x: 35, y: 50 }, { x: 40, y: 9 }, { x: 40, y: 91 }, { x: 86, y: 50 }],
  links: [
    { a: 0, b: 1, via: [23, 30] },
    { a: 0, b: 1, via: [48, 30] },
    { a: 0, b: 2, via: [23, 70] },
    { a: 0, b: 2, via: [48, 70] },
    { a: 0, b: 3, via: [62, 50] },
    { a: 1, b: 3, via: [78, 28] },
    { a: 2, b: 3, via: [78, 72] },
  ],
}

/** A small net with rings in it: I is four steps from A. */
export const NET: Net = {
  points: [
    { x: 4, y: 50 }, { x: 27, y: 10 }, { x: 27, y: 50 }, { x: 27, y: 90 }, { x: 52, y: 10 },
    { x: 52, y: 74 }, { x: 75, y: 28 }, { x: 75, y: 84 }, { x: 96, y: 52 },
  ],
  links: [[0, 1], [0, 2], [0, 3], [1, 4], [1, 2], [2, 5], [3, 5], [4, 6], [5, 7], [6, 8], [7, 8], [5, 6]].map(([a, b]) => ({ a, b })),
}

/** Roads with minutes: from A to F the way with the fewest roads is not the quickest. */
export const ROADS: Net = {
  points: [{ x: 4, y: 40 }, { x: 50, y: 6 }, { x: 24, y: 70 }, { x: 50, y: 98 }, { x: 76, y: 62 }, { x: 96, y: 40 }],
  links: [
    { a: 0, b: 1, length: 9 },
    { a: 1, b: 5, length: 8 },
    { a: 0, b: 2, length: 3 },
    { a: 2, b: 3, length: 2 },
    { a: 3, b: 4, length: 3 },
    { a: 4, b: 5, length: 2 },
    { a: 1, b: 2, length: 4 },
    { a: 2, b: 4, length: 7 },
  ],
}

/** Where a bridge that did not stand in the city goes, by its pair: clear of the other lines. */
export const SPARE: Readonly<Record<string, readonly [number, number]>> = { '0-3': [61, 37], '1-2': [2, 50] }

export const joins = (link: Link, a: number, b: number): boolean => (link.a === a && link.b === b) || (link.a === b && link.b === a)

/** How many lines end at each point. */
export function degrees(links: readonly Link[], points: number): number[] {
  const out: number[] = Array.from({ length: points }, () => 0)
  for (const { a, b } of links) {
    out[a]++
    out[b]++
  }
  return out
}

export const oddPoints = (links: readonly Link[], points: number): number => degrees(links, points).filter((d) => d % 2).length

/** The points linked with one, in the order of the alphabet. */
export function neighbours(links: readonly Link[], point: number): number[] {
  const out = links.flatMap((l) => (l.a === point ? [l.b] : l.b === point ? [l.a] : []))
  return [...new Set(out)].sort((a, b) => a - b)
}

export type ListKind = 'queue' | 'stack'

export interface Search {
  /** The waiting points: a queue gives the first, a stack the last. */
  list: readonly number[]
  taken: readonly number[]
  /** Steps from the start along the way the search came; null for a point not yet seen. */
  steps: readonly (number | null)[]
  from: readonly (number | null)[]
}

export function begin(points: number, start: number): Search {
  const steps: (number | null)[] = Array.from({ length: points }, () => null)
  steps[start] = 0
  return { list: [start], taken: [], steps, from: Array.from({ length: points }, () => null) }
}

export const nextOf = (search: Search, kind: ListKind): number | null => (kind === 'queue' ? search.list[0] : search.list.at(-1)) ?? null

/** One point is taken and its neighbours join the list. With `marks` none comes back twice. */
export function take(links: readonly Link[], search: Search, kind: ListKind, marks: boolean): Search {
  const point = nextOf(search, kind)
  if (point === null) return search
  const list = kind === 'queue' ? search.list.slice(1) : search.list.slice(0, -1)
  const taken = [...search.taken, point]
  const steps = [...search.steps]
  const from = [...search.from]
  for (const next of neighbours(links, point)) {
    if (marks && taken.includes(next)) continue
    const waits = list.indexOf(next)
    if (marks && waits >= 0) {
      // A queue keeps its place for it; in a stack it goes to the top, as depth first asks.
      if (kind === 'queue') continue
      list.splice(waits, 1)
    } else if (steps[next] !== null && !marks) {
      list.push(next)
      continue
    }
    list.push(next)
    steps[next] = steps[point]! + 1
    from[next] = point
  }
  return { list, taken, steps, from }
}

/** The fewest minutes from one point to another, over every way that visits no point twice. */
export function quickest(links: readonly Link[], from: number, to: number, seen: readonly number[] = [from]): number {
  if (from === to) return 0
  let best = Infinity
  for (const l of links) {
    if (l.a !== from && l.b !== from) continue
    const next = l.a === from ? l.b : l.a
    if (seen.includes(next)) continue
    best = Math.min(best, (l.length ?? 1) + quickest(links, next, to, [...seen, next]))
  }
  return best
}

/** Minutes along a way given point by point. */
export function minutes(links: readonly Link[], way: readonly number[]): number {
  return way.slice(1).reduce((sum, b, i) => sum + (links.find((l) => joins(l, way[i], b))?.length ?? Infinity), 0)
}

/** How far a place is from the straight segment between two others. */
function apart(p: Point, a: Point, b: Point): number {
  const dx = b.x - a.x
  const dy = b.y - a.y
  const u = Math.max(0, Math.min(1, ((p.x - a.x) * dx + (p.y - a.y) * dy) / (dx * dx + dy * dy || 1)))
  return Math.hypot(p.x - a.x - u * dx, p.y - a.y - u * dy)
}

/** A bend for a new line that would otherwise run through a third point. */
export function bendFor(points: readonly Point[], a: number, b: number): readonly [number, number] | undefined {
  const p = points[a]
  const q = points[b]
  const others = points.filter((_, i) => i !== a && i !== b)
  const length = Math.hypot(q.x - p.x, q.y - p.y) || 1
  const nx = -(q.y - p.y) / length
  const ny = (q.x - p.x) / length
  for (const by of [0, 14, -14, 26, -26, 40, -40]) {
    const via = { x: (p.x + q.x) / 2 + nx * by, y: (p.y + q.y) / 2 + ny * by }
    if (via.x < 0 || via.x > 100 || via.y < 0 || via.y > 100) continue
    // The curve through `via`, sampled.
    const cx = 2 * via.x - (p.x + q.x) / 2
    const cy = 2 * via.y - (p.y + q.y) / 2
    const curve = Array.from({ length: 11 }, (_, i) => {
      const t = i / 10
      return { x: (1 - t) ** 2 * p.x + 2 * t * (1 - t) * cx + t * t * q.x, y: (1 - t) ** 2 * p.y + 2 * t * (1 - t) * cy + t * t * q.y }
    })
    if (others.every((o) => curve.slice(1).every((c, i) => apart(o, curve[i], c) > 9))) return by === 0 ? undefined : [via.x, via.y]
  }
  return undefined
}
