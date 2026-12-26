import { describe, expect, it, vi } from 'vitest'
import { begin, CITY, degrees, minutes, NET, neighbours, oddPoints, quickest, ROADS, take, type ListKind } from './math'
import { END, FROM, GraphModel, SOUGHT, TAKES } from './model.svelte'

// Nothing here waits for a frame: the state is set before the picture moves.
vi.stubGlobal('requestAnimationFrame', () => 1)
vi.stubGlobal('cancelAnimationFrame', () => undefined)

function all(kind: ListKind) {
  let search = begin(NET.points.length, FROM)
  while (search.list.length) search = take(NET.links, search, kind, true)
  return search
}

/** Depth first as a function that calls itself, the neighbours from the last letter to the first. */
function deep(point: number, seen: number[] = []): number[] {
  seen.push(point)
  for (const next of neighbours(NET.links, point).reverse()) if (!seen.includes(next)) deep(next, seen)
  return seen
}

describe('graphs', () => {
  it('counts the city as the texts say', () => {
    expect(degrees(CITY.links, 4)).toEqual([5, 3, 3, 3])
    expect(oddPoints(CITY.links, 4)).toBe(4)
  })

  it('goes out in rings with a queue', () => {
    const search = all('queue')
    expect(search.steps).toEqual([0, 1, 1, 1, 2, 2, 3, 3, 4])
    expect(search.taken.map((p) => search.steps[p])).toEqual([0, 1, 1, 1, 2, 2, 3, 3, 4])
  })

  it('goes depth first with a stack', () => {
    expect(all('stack').taken).toEqual(deep(FROM))
  })

  it('has a quickest road that is not the one with the fewest links', () => {
    expect(quickest(ROADS.links, FROM, END)).toBe(10)
    expect(minutes(ROADS.links, [0, 1, 5])).toBe(17)
    expect(minutes(ROADS.links, [0, 2, 3, 4, 5])).toBe(10)
  })

  it('walks the city only after a bridge is changed', () => {
    const m = new GraphModel()
    m.show('odd')
    m.build(true)
    m.tap(1)
    m.tap(2)
    expect([m.links.length, m.odd]).toEqual([8, 2])
    m.build(false)
    // From D over all eight bridges, ending on the island.
    const way = [3, 1, 0, 1, 2, 0, 2, 3, 0]
    for (const p of way) m.tap(p)
    expect(m.note).toBeNull()
    expect([m.walked, m.done]).toEqual([true, true])
  })

  it('does not take a walk over fewer bridges for the goal', () => {
    const m = new GraphModel()
    m.show('odd')
    m.build(true)
    // The one bridge between the island and D goes: six are left and can be walked.
    for (const p of [0, 3, 0, 3]) m.tap(p)
    m.build(false)
    expect(m.links.length).toBe(6)
    for (const p of [1, 0, 1, 3, 2, 0, 2]) m.tap(p)
    expect([m.walked, m.done]).toEqual([true, false])
  })

  it('never finds a walk over the seven bridges', () => {
    const m = new GraphModel()
    for (const p of [1, 0, 1, 3, 0, 2, 3]) m.tap(p)
    expect(m.used.length).toBe(6)
    m.show('odd')
    m.tap(0)
    m.tap(1)
    m.tap(2)
    expect(m.note).toBe('no-bridge')
  })

  it('draws the city from its bridges', () => {
    const m = new GraphModel()
    m.show('shape')
    m.tap(1)
    m.tap(2)
    expect([m.note, m.links.length]).toEqual(['none-here', 0])
    for (const p of [0, 3, 0, 3]) m.tap(p)
    expect([m.note, m.links.length]).toEqual(['too-many', 0])
    for (const { a, b } of CITY.links) {
      expect(m.done).toBe(false)
      m.tap(a)
      m.tap(b)
    }
    expect([m.done, m.degrees]).toEqual([true, [5, 3, 3, 3]])
  })

  it('asks for one new link that brings I two steps away', () => {
    const m = new GraphModel()
    m.show('rings')
    m.runAll()
    expect([m.search.steps[SOUGHT], m.done]).toEqual([4, false])
    m.tap(2)
    m.tap(SOUGHT)
    m.runAll()
    expect([m.search.steps[SOUGHT], m.done]).toEqual([2, true])
  })

  it('takes the stack walk tap by tap', () => {
    const m = new GraphModel()
    m.show('order')
    m.tap(5)
    expect(m.note).toBe('not-next')
    while (!m.over) m.tap(m.next!)
    expect(m.done).toBe(true)
  })

  it('goes round in circles without marks', () => {
    const m = new GraphModel()
    m.show('order')
    m.list('queue')
    m.remember(false)
    while (!m.over) m.tap(m.next!)
    expect([m.search.taken.length, m.note]).toEqual([TAKES, 'circles'])
    expect(new Set(m.search.taken).size).toBeLessThan(NET.points.length)
  })

  it('asks for the quickest way', () => {
    const m = new GraphModel()
    m.show('length')
    m.tap(1)
    m.tap(5)
    expect([m.time, m.done]).toEqual([17, false])
    m.restart()
    m.tap(3)
    expect(m.note).toBe('no-road')
    for (const p of [2, 3, 4, 5]) m.tap(p)
    expect([m.time, m.done]).toEqual([10, true])
  })
})
