import { describe, expect, it } from 'vitest'
import { cells, layout, neighbour, readingOrder, type LayoutItem } from './layout'

const item = (id: string, ...requires: string[]): LayoutItem => ({ id, requires })
// The built-in topics with the robotics plan first.
const TOPICS = [
  item('slope'),
  item('parabola', 'slope'),
  item('sine'),
  item('harmonic', 'sine'),
  item('ohm', 'slope'),
  item('search', 'powers'),
  item('powers'),
]
const wide = { width: 200, gapX: 50, gapY: 20, vertical: false, wrap: 2 }

describe('layout', () => {
  it('puts a topic a step after what it builds on and keeps each chain in its lane', () => {
    const at = cells(TOPICS)
    expect(at.get('slope')).toEqual({ step: 0, lane: 0 })
    expect(at.get('parabola')).toEqual({ step: 1, lane: 0 })
    expect(at.get('sine')).toEqual({ step: 0, lane: 1 })
    expect(at.get('harmonic')).toEqual({ step: 1, lane: 1 })
    expect(at.get('ohm')).toEqual({ step: 1, lane: 2 })
    expect(at.get('powers')).toEqual({ step: 0, lane: 3 })
    expect(at.get('search')).toEqual({ step: 1, lane: 3 })
  })

  it('never overlaps two nodes, whatever their heights, and draws every prerequisite', () => {
    for (const vertical of [false, true]) {
      const heights = { slope: 200, parabola: 60, ohm: 130 }
      const { nodes, edges, bounds } = layout(TOPICS, heights, { ...wide, vertical })
      for (const a of nodes)
        for (const b of nodes)
          if (a.id < b.id) expect(a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y, `${a.id} ${b.id}`).toBe(true)
      expect(edges.map((e) => `${e.from}>${e.to}`).sort()).toEqual(['powers>search', 'sine>harmonic', 'slope>ohm', 'slope>parabola'])
      expect(bounds.w).toBe(Math.max(...nodes.map((n) => n.x + n.w)))
    }
  })

  it('wraps the lanes in pairs on a narrow canvas', () => {
    const { nodes, bounds } = layout(TOPICS, {}, { ...wide, vertical: true })
    expect(bounds.w).toBe(450)
    expect(readingOrder(nodes).slice(0, 4)).toEqual(['slope', 'sine', 'parabola', 'harmonic'])
  })

  it('handles one topic, none, a prerequisite outside the list and a cycle', () => {
    expect(layout([item('a', 'gone')], {}, wide).edges).toEqual([])
    expect(layout([], {}, wide).bounds).toEqual({ x: 0, y: 0, w: 0, h: 0 })
    expect(layout([item('a', 'b'), item('b', 'a')], {}, wide).nodes).toHaveLength(2)
  })
})

describe('keyboard neighbours', () => {
  const { nodes } = layout(TOPICS, { slope: 120 }, wide)

  it('moves to the nearest node in the direction of the arrow', () => {
    expect(neighbour(nodes, 'slope', 'right')).toBe('parabola')
    expect(neighbour(nodes, 'parabola', 'left')).toBe('slope')
    expect(neighbour(nodes, 'slope', 'down')).toBe('sine')
    expect(neighbour(nodes, 'harmonic', 'up')).toBe('parabola')
    expect(neighbour(nodes, 'ohm', 'down')).toBe('search')
  })

  it('stays put at the edge', () => {
    expect(neighbour(nodes, 'slope', 'left')).toBeNull()
    expect(neighbour(nodes, 'slope', 'up')).toBeNull()
    expect(neighbour(nodes, 'nothing', 'up')).toBeNull()
  })
})
