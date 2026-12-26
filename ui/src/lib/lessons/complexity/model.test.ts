import { describe, expect, it, vi } from 'vitest'
import { halves, looks, merged, mixed, pairs } from './math'
import { ComplexityModel } from './model.svelte'

// Nothing here waits for a frame: the state is set before the picture moves.
vi.stubGlobal('requestAnimationFrame', () => 1)
vi.stubGlobal('cancelAnimationFrame', () => undefined)

describe('complexity', () => {
  it('counts as the texts say', () => {
    expect([pairs(8), pairs(16), pairs(1000), pairs(2000)]).toEqual([28, 120, 499_500, 1_999_000])
    expect(halves(16)).toHaveLength(5)
    expect(halves(17)).toHaveLength(6)
    expect(halves(1_000_000)).toHaveLength(21)
    expect([looks(8, 3), looks(8, 8)]).toEqual([3, 8])
  })

  it('sorts one round at a time', () => {
    const values = mixed(16)
    expect([...values].sort((a, b) => a - b)).toEqual([...Array(16).keys()])
    expect(merged(values, 4)).toEqual([...Array(16).keys()])
    expect(merged(values, 1)).not.toEqual(merged(values, 4))
  })

  it('reports the goals', () => {
    const m = new ComplexityModel()
    m.show('row')
    m.hide(8)
    m.resize(16)
    expect(m.done).toBe(false)
    m.hide(16)
    expect(m.done).toBe(true)
    m.show('pairs')
    m.resize(12)
    expect(m.done).toBe(false)
    m.resize(16)
    expect(m.done).toBe(true)
    m.show('halve')
    m.resize(16)
    expect(m.done).toBe(false)
    m.resize(17)
    m.resize(16)
    expect(m.done).toBe(true)
    m.show('fade')
    m.stretch(2)
    expect([m.long, m.done]).toEqual([100, false])
    m.stretch(3)
    expect(m.done).toBe(true)
    m.show('sort')
    m.double(1)
    m.double(1)
    for (let i = 0; i < 4; i++) m.merge()
    expect(m.done).toBe(false)
    m.merge()
    expect([m.moves, m.done]).toEqual([160, true])
  })
})
