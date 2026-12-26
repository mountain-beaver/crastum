import { describe, expect, it, vi } from 'vitest'
import { average, BY_HAND, cellOf, chains, longest, looks, movedKeys, OPENING, SEQUENCE, SOUGHT, TWELVES } from './math'
import { HashModel } from './model.svelte'

// Nothing here waits for a frame: the state is set before the picture moves.
vi.stubGlobal('requestAnimationFrame', () => 1)
vi.stubGlobal('cancelAnimationFrame', () => undefined)

describe('hash table', () => {
  it('computes places as the texts say', () => {
    expect([cellOf(SOUGHT, 16), looks(OPENING, 16, SOUGHT)]).toEqual([13, 1])
    expect(BY_HAND.map((k) => cellOf(k, 8))).toEqual([5, 2, 0, 7])
    expect(chains([1, 9, 17], 8)[1]).toEqual([1, 9, 17])
    expect([looks([1, 9, 17], 8, 17), average([1, 9, 17], 8)]).toEqual([3, 2])
    expect(new Set(SEQUENCE).size).toBe(SEQUENCE.length)
  })

  it('doubles so that a key stays or goes on by the old number of cells', () => {
    for (const key of SEQUENCE) expect([0, 8]).toContain(cellOf(key, 16) - cellOf(key, 8))
    expect(movedKeys([29, 48], 8, 16)).toEqual([29])
  })

  it('spreads multiples of 12 only when the size shares nothing with 12', () => {
    const spread = [6, 7, 8, 9, 10, 11, 12].filter((m) => longest(TWELVES, m) === 1)
    expect(spread).toEqual([7, 11])
    expect(longest(TWELVES, 12)).toBe(6)
    expect(new Set(TWELVES.map((k) => cellOf(k, 8)))).toEqual(new Set([4, 0]))
  })

  it('takes a key only into the cell of the rule', () => {
    const m = new HashModel()
    m.show('place')
    m.drop(0)
    expect([m.refused, m.keys.length]).toEqual([0, 0])
    for (const key of BY_HAND) {
      expect(m.done).toBe(false)
      m.drop(cellOf(key, 8))
    }
    expect([m.done, m.waiting]).toEqual([true, null])
  })

  it('reaches the goal of the chain', () => {
    const m = new HashModel()
    m.show('collide')
    m.choose(29)
    expect(m.blocked).toBe('there')
    m.put()
    expect(m.keys).toEqual(BY_HAND)
    m.choose(37)
    m.put()
    expect(m.done).toBe(false)
    m.choose(45)
    m.put()
    expect([m.longest, m.done]).toEqual([3, true])
    m.find(45)
    expect([m.sought, m.cost]).toEqual([45, 3])
  })

  it('stops at the room of the model and starts again', () => {
    const m = new HashModel()
    m.show('collide')
    for (let key = 1; m.blocked !== 'table' && key <= 99; key++) {
      m.choose(key)
      m.put()
    }
    expect(m.blocked).toBe('table')
    m.restart()
    expect(m.keys).toEqual(BY_HAND)
  })

  it('crowds and doubles the table', () => {
    const m = new HashModel()
    m.show('grow')
    while (m.average < 2) m.add()
    expect([m.keys.length, m.done]).toEqual([11, false])
    m.double()
    expect(m.cells).toBe(8)
    expect(m.average).toBeLessThanOrEqual(1.5)
    expect(m.done).toBe(true)
    expect(m.moved!.size).toBeGreaterThan(0)
  })

  it('needs a crowded table first, and can still reach the goal later', () => {
    const m = new HashModel()
    m.show('grow')
    m.double()
    expect(m.done).toBe(false)
    while (m.more) m.add()
    expect(m.average).toBeGreaterThanOrEqual(2)
    m.double()
    expect(m.done).toBe(true)
  })

  it('finds the size at which the twelves part', () => {
    const m = new HashModel()
    m.show('rule')
    for (const size of [11, 8, 6]) {
      m.resize(size)
      m.rest()
      expect(m.done).toBe(false)
    }
    m.resize(7)
    expect(m.done).toBe(false)
    m.rest()
    expect(m.done).toBe(true)
  })

  it('answers the guess and finds the sought key in one look', () => {
    const m = new HashModel()
    expect(m.guess('twenty')).toEqual({ reply: 'twenty' })
    expect([m.sought, m.cost]).toEqual([SOUGHT, 1])
  })
})
