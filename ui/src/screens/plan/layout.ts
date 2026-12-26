// Where the topics of the map stand. A topic sits one step after the topics it builds on; a
// chain keeps to its own lane, in the order given (the plan's topics first). On a wide canvas
// steps run left to right; on a narrow one they run top to bottom and the lanes wrap in pairs.
import type { Box } from './viewport'

export interface LayoutItem {
  id: string
  requires: readonly string[]
}

export interface Placed extends Box {
  id: string
}

export interface Edge {
  from: string
  to: string
  d: string
}

export interface LayoutOptions {
  width: number
  gapX: number
  gapY: number
  /** Steps run top to bottom. */
  vertical: boolean
  /** Lanes beside each other before the next band starts (vertical only). */
  wrap: number
}

/** Height assumed until a node is measured. */
export const NODE_HEIGHT = 96

/** Step and lane of every item. A prerequisite outside the list is ignored. */
export function cells(items: readonly LayoutItem[]): Map<string, { step: number; lane: number }> {
  const byId = new Map(items.map((x) => [x.id, x]))
  const out = new Map<string, { step: number; lane: number }>()
  const taken = new Set<string>()
  const open = new Set<string>()
  let lanes = 0
  const place = (item: LayoutItem) => {
    if (out.has(item.id) || open.has(item.id)) return
    open.add(item.id)
    let parent: { step: number; lane: number } | null = null
    for (const id of item.requires) {
      const before = byId.get(id)
      if (!before) continue
      place(before)
      const cell = out.get(id)
      if (cell && (!parent || cell.step > parent.step)) parent = cell
    }
    const step = parent ? parent.step + 1 : 0
    let lane = parent ? parent.lane : lanes
    while (taken.has(`${step}:${lane}`)) lane++
    lanes = Math.max(lanes, lane + 1)
    taken.add(`${step}:${lane}`)
    out.set(item.id, { step, lane })
    open.delete(item.id)
  }
  for (const item of items) place(item)
  return out
}

/** Positions, prerequisite curves and the box around everything, in map units. */
export function layout(items: readonly LayoutItem[], heights: Readonly<Record<string, number>>, o: LayoutOptions): { nodes: Placed[]; edges: Edge[]; bounds: Box } {
  const at = cells(items)
  const wrap = o.vertical ? Math.max(1, o.wrap) : Infinity
  const steps = Math.max(0, ...[...at.values()].map((c) => c.step)) + 1
  const slot = (id: string) => {
    const { step, lane } = at.get(id)!
    if (!o.vertical) return { column: step, row: lane }
    return { column: lane % wrap, row: Math.floor(lane / wrap) * steps + step }
  }
  const height = (id: string) => heights[id] || NODE_HEIGHT
  const rows = new Map<number, number>()
  for (const item of items) {
    const { row } = slot(item.id)
    rows.set(row, Math.max(rows.get(row) ?? 0, height(item.id)))
  }
  const tops = new Map<number, number>()
  let y = 0
  for (const row of [...rows.keys()].sort((a, b) => a - b)) {
    tops.set(row, y)
    y += rows.get(row)! + o.gapY
  }
  const nodes = items.map((item): Placed => {
    const { column, row } = slot(item.id)
    return { id: item.id, x: column * (o.width + o.gapX), y: tops.get(row)!, w: o.width, h: height(item.id) }
  })
  const placed = new Map(nodes.map((n) => [n.id, n]))
  const edges = items.flatMap((item) =>
    item.requires.flatMap((id): Edge[] => {
      const a = placed.get(id)
      const b = placed.get(item.id)
      if (!a || !b) return []
      let d: string
      if (o.vertical) {
        const [x1, y1, x2, y2] = [a.x + a.w / 2, a.y + a.h, b.x + b.w / 2, b.y]
        const mid = (y1 + y2) / 2
        d = `M${x1},${y1} C${x1},${mid} ${x2},${mid} ${x2},${y2}`
      } else {
        const [x1, y1, x2, y2] = [a.x + a.w, a.y + a.h / 2, b.x, b.y + b.h / 2]
        const mid = (x1 + x2) / 2
        d = `M${x1},${y1} C${mid},${y1} ${mid},${y2} ${x2},${y2}`
      }
      return [{ from: id, to: item.id, d }]
    }),
  )
  const w = Math.max(0, ...nodes.map((n) => n.x + n.w))
  const h = Math.max(0, ...nodes.map((n) => n.y + n.h))
  return { nodes, edges, bounds: { x: 0, y: 0, w, h } }
}

/** Reading order: row by row, left to right. */
export function readingOrder(nodes: readonly Placed[]): string[] {
  return [...nodes].sort((a, b) => a.y - b.y || a.x - b.x).map((n) => n.id)
}

export type Direction = 'left' | 'right' | 'up' | 'down'

/** The nearest node in a direction, favouring the same row or column; null at the edge. */
export function neighbour(nodes: readonly Placed[], id: string, direction: Direction): string | null {
  const from = nodes.find((n) => n.id === id)
  if (!from) return null
  const centre = (n: Placed) => [n.x + n.w / 2, n.y + n.h / 2]
  const [x, y] = centre(from)
  let best: { id: string; score: number } | null = null
  for (const n of nodes) {
    if (n.id === id) continue
    const [nx, ny] = centre(n)
    const sideways = direction === 'left' || direction === 'right'
    const ahead = (sideways ? nx - x : ny - y) * (direction === 'left' || direction === 'up' ? -1 : 1)
    // Cards of one row differ in height: only another row counts as up or down.
    const apart = sideways ? Math.abs(nx - x) >= from.w / 2 : Math.abs(n.y - from.y) >= 1
    if (ahead <= 0 || !apart) continue
    const score = ahead + 2 * Math.abs(sideways ? ny - y : nx - x)
    if (!best || score < best.score) best = { id: n.id, score }
  }
  return best?.id ?? null
}

/** Centre each rank on its parents, keeping room for siblings. */
export function goalLayout(items: readonly LayoutItem[]) {
  const ranks = cells(items)
  const rows: Placed[][] = []
  // A hand-written list may have no dependencies. Keep it compact without inventing edges.
  const flat = items.every(item => !item.requires.length)
  const nodes = items.map(({ id }, index) => {
    const row = flat ? Math.floor(index / 3) : ranks.get(id)!.step
    const node = { id, x: 0, y: row * 160, w: 312, h: 96 }
    rows[row] ??= []
    rows[row].push(node)
    return node
  })
  const edges = items.flatMap(item => item.requires.map(from => ({ from, to: item.id })))
  const byId = new Map(nodes.map(n => [n.id, n]))
  function align(row: Placed[], parents: boolean) {
    for (const n of row) {
      const connected = edges.filter(e => (parents ? e.to : e.from) === n.id)
        .map(e => byId.get(parents ? e.from : e.to)).filter(a => a !== undefined)
      if (connected.length) n.x = connected.reduce((sum, p) => sum + p.x, 0) / connected.length
    }
    row.sort((a, b) => a.x - b.x)
    const left = row.map(n => n.x)
    for (let i = 1; i < row.length; i++) left[i] = Math.max(left[i], left[i - 1] + 342)
    for (let i = row.length - 2; i >= 0; i--) row[i].x = Math.min(row[i].x, row[i + 1].x - 342)
    row.forEach((n, i) => { n.x = (left[i] + n.x) / 2 })
  }
  for (let pass = 0; pass < 5; pass++) {
    for (const row of rows) align(row, true)
    for (const row of [...rows].reverse()) align(row, false)
  }
  const start = Math.min(...nodes.map(n => n.x))
  for (const n of nodes) n.x -= start
  const paths = edges.flatMap(({ from, to }) => {
    const a = byId.get(from)
    const b = byId.get(to)
    if (!a || !b) return []
    const x = a.x + a.w / 2, y = a.y + a.h, end = b.x + b.w / 2, bottom = b.y - 3
    const bend = (bottom - y) * 0.62
    const d = `M${x} ${y}C${x} ${y + bend} ${end} ${bottom - bend} ${end} ${bottom}m-6 -6l6 6 6 -6`
    return [{ from, to, d }]
  })
  return { nodes, edges: paths, bounds: { x: 0, y: 0, w: Math.max(0, ...nodes.map(n => n.x + n.w)), h: Math.max(0, rows.length * 160 - 64) } }
}

export function alongEdge(nodes: Placed[], edges: Edge[], id: string, direction: Direction) {
  if (direction === 'left' || direction === 'right') return neighbour(nodes, id, direction)
  const adjacent = edges.filter(e => (direction === 'up' ? e.to : e.from) === id).map(e => direction === 'up' ? e.from : e.to)
  if (!edges.length) return neighbour(nodes, id, direction)
  return neighbour(nodes.filter(n => n.id === id || adjacent.includes(n.id)), id, direction)
}
