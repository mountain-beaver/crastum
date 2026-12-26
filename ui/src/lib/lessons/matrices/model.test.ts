import { describe, expect, it, vi } from 'vitest'
import { MatrixModel } from './model.svelte'

// Nothing here waits for a frame: the state is set before the picture moves.
vi.stubGlobal('requestAnimationFrame', () => 1)
vi.stubGlobal('cancelAnimationFrame', () => undefined)

describe('matrices', () => {
  it('answers a guess by how it was wrong', () => {
    for (const [at, reply] of [[[0, 3], 'hit'], [[1, 2], 'stayed'], [[4, 2], 'miss']] as const) {
      const m = new MatrixModel()
      m.point(at)
      expect(m.guess()).toEqual({ reply })
    }
  })

  it('reports the goals', () => {
    const m = new MatrixModel()
    m.show('columns')
    m.set('i', [0, 1])
    expect(m.done).toBe(false)
    m.set('j', [-1.1, 0.1])
    expect(m.done).toBe(true)
    m.show('mix')
    m.mix(1, 2)
    expect(m.done).toBe(false)
    m.mix(2, -1)
    expect([m.mixed, m.done]).toEqual([[5, 1], true])
    m.show('order')
    m.make('turn')
    m.make('stretch')
    expect(m.done).toBe(false)
    m.make('stretch')
    expect(m.moves).toEqual(['stretch'])
    m.make('turn')
    expect([m.product, m.done]).toEqual([{ i: [0, 2], j: [-1, 0] }, true])
    m.show('area')
    m.set('i', [0, 0])
    expect(m.done).toBe(false)
    m.set('i', [1, 3])
    expect([m.area, m.done]).toEqual([0, true])
  })
})
