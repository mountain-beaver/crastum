import { describe, expect, it, vi } from 'vitest'
import { ANNA_GAINS, annaAt, AREA_ASKED, BORIS_GAINS, borisAt, cube, FEWEST, place, RACE, rise, RISE_DISTANCE, SPAN, sums, walked } from './math'
import { IntegralModel } from './model.svelte'

// Nothing here waits for a frame: the state is set before the picture moves.
vi.stubGlobal('requestAnimationFrame', () => 1)
vi.stubGlobal('cancelAnimationFrame', () => undefined)

describe('the integral', () => {
  it('agrees with the numbers of the texts', () => {
    expect([annaAt(RACE), borisAt(RACE), ANNA_GAINS, BORIS_GAINS]).toEqual([40, 35, 9, 4])
    // Thin strips come to the stated distance, and the true one stays between the two sums.
    expect(sums(4000).lower).toBeCloseTo(RISE_DISTANCE, 1)
    for (const n of [1, 2, 7, 15, 60]) {
      const s = sums(n)
      expect(s.lower).toBeLessThan(RISE_DISTANCE)
      expect(s.upper).toBeGreaterThan(RISE_DISTANCE)
    }
    expect([rise(0), rise(SPAN)]).toEqual([2, 7])
    expect(FEWEST).toBe(15)
    expect(sums(15).gap).toBeCloseTo(2, 9)
    expect(sums(14).gap).toBeGreaterThan(2)
    expect([place(4), place(5), walked(5)]).toEqual([0, -5, 13])
    expect(cube(3) - cube(1)).toBe(AREA_ASKED)
  })

  it('reports the goals, each only when the learner stops at the answer', () => {
    const m = new IntegralModel()
    expect(m.guess('anna')).toMatchObject({ reply: 'anna' })
    m.show('strips')
    m.cut(40)
    m.settleCut()
    expect(m.done).toBe(false)
    m.cut(15)
    m.settleCut()
    expect(m.done).toBe(true)
    m.show('signed')
    m.edge(5)
    m.edge(6)
    // Passing over the answer while dragging does not count.
    m.settleEdge()
    expect(m.done).toBe(false)
    m.edge(5)
    m.settleEdge()
    expect(m.done).toBe(true)
    m.show('running')
    m.run(5)
    m.settleRun()
    expect(m.done).toBe(false)
    m.run(4)
    m.settleRun()
    expect([m.reached, m.done]).toEqual([5, true])
    m.show('anti')
    m.lift(7)
    m.stretch(2.9)
    m.settleStretch()
    expect(m.done).toBe(false)
    m.stretch(3)
    m.settleStretch()
    expect(m.done).toBe(true)
  })

  it('keeps every edge inside its ends', () => {
    const m = new IntegralModel()
    m.cut(0)
    expect(m.n).toBe(1)
    m.cut(999)
    expect(m.n).toBe(60)
    m.edge(-1)
    expect(m.b).toBe(0)
    m.run(9)
    expect(m.x).toBe(6)
    m.stretch(0)
    expect(m.end).toBe(1)
  })
})
