import { describe, expect, it, vi } from 'vitest'
import { at, calls as fibCalls, fewest, moved, rows, run, tower } from './math'
import { RecursionModel } from './model.svelte'

// Nothing here waits for a frame: the state is set before the picture moves.
vi.stubGlobal('requestAnimationFrame', () => 1)
vi.stubGlobal('cancelAnimationFrame', () => undefined)

describe('recursion', () => {
  it('counts as the texts say', () => {
    expect([1, 2, 3, 10].map(fewest)).toEqual([1, 3, 7, 1023])
    expect([2, 3, 4, 5, 6].map((n) => fibCalls(n, false).length)).toEqual([3, 5, 9, 15, 25])
    expect([2, 3, 4, 5, 6].map((n) => fibCalls(n, true).length)).toEqual([3, 5, 7, 9, 11])
    expect(rows(new Set(['root', 'music', 'old', 'photos', 'summer', 'sea', 'docs']))[0].total).toBe(20)
    expect(moved(tower(2), 0, 1)).toEqual([[2], [1], []])
    expect(moved([[2], [1], []], 0, 1)).toBeNull()
  })

  it('runs a function that calls itself', () => {
    const out = (before: boolean, after: boolean) => {
      const { events } = run({ start: 3, step: 1, before, after })
      return at(events, events.length).written
    }
    expect(out(true, false)).toEqual([3, 2, 1])
    expect(out(false, true)).toEqual([1, 2, 3])
    expect(out(true, true)).toEqual([3, 2, 1, 1, 2, 3])
    expect(run({ start: 4, step: 2, before: false, after: false }).full).toBe(false)
    expect(run({ start: 5, step: 2, before: false, after: false }).full).toBe(true)
  })

  it('reports the goals', () => {
    const m = new RecursionModel()
    m.show('tower')
    // The seven moves of three rings, from the left peg to the right one.
    for (const [from, to] of [[0, 2], [0, 1], [2, 1], [0, 2], [1, 0], [1, 2], [0, 2]]) {
      expect(m.done).toBe(false)
      m.peg(from)
      m.peg(to)
    }
    expect([m.moves, m.done]).toEqual([7, true])
    m.show('folders')
    m.openFolder('photos')
    m.openFolder('summer')
    expect(m.done).toBe(false)
    m.openFolder('sea')
    expect(m.done).toBe(true)
    m.show('stop')
    for (let i = 0; i < 40 && !m.ended; i++) m.next()
    expect(m.done).toBe(false)
    m.edit({ start: 5 })
    m.runAll()
    // The goal waits for the last event; here no frame ever comes, so the run is put there.
    expect(m.done).toBe(false)
    m.play.at = m.traced.events.length
    m.play.stop()
    m.finish()
    expect(m.done).toBe(true)
    m.show('back')
    m.runAll()
    m.play.at = m.traced.events.length
    m.play.stop()
    m.finish()
    expect(m.done).toBe(false)
    m.edit({ before: false, after: true })
    while (!m.done && !m.ended) m.next()
    expect(m.done).toBe(true)
    m.show('memo')
    m.setN(6)
    expect(m.done).toBe(false)
    m.remember(true)
    expect([m.tree.length, m.done]).toEqual([11, true])
  })
})
