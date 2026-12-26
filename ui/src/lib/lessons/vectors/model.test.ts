import { describe, expect, it, vi } from 'vitest'
import { VectorModel } from './model.svelte'

// Nothing here waits for a frame: the state is set before the picture moves.
vi.stubGlobal('requestAnimationFrame', () => 1)
vi.stubGlobal('cancelAnimationFrame', () => undefined)

describe('vectors', () => {
  it('reports the goals', () => {
    const m = new VectorModel()
    expect(m.guess('longer')).toMatchObject({ reply: 'longer' })
    m.show('step')
    m.draw([3, 1])
    expect(m.done).toBe(false)
    m.draw([3.2, 1.9])
    expect([m.own, m.done]).toEqual([[3, 2], true])
    m.show('sum')
    m.steer(-2)
    expect(m.done).toBe(false)
    m.steer(-2.9)
    expect([m.total, m.done]).toEqual([[0, 4], true])
    m.show('scale')
    m.stretch(1.5)
    expect(m.done).toBe(false)
    m.stretch(-1.5)
    expect([m.reach, m.done]).toEqual([[1, -4], true])
    m.show('along')
    m.turnTo([0, 0])
    expect(m.done).toBe(false)
    m.turnTo([-1, 2])
    expect([m.product, m.done]).toEqual([0, true])
  })
})
