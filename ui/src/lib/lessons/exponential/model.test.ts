import { describe, expect, it, vi } from 'vitest'
import { covered, firstAhead, isNatural, SOUGHT } from './math'
import { ExponentialModel } from './model.svelte'

// Nothing here waits for a frame: the state is set before the picture moves.
vi.stubGlobal('requestAnimationFrame', () => 1)
vi.stubGlobal('cancelAnimationFrame', () => undefined)

describe('the exponential', () => {
  it('has the numbers of the texts: the pond, the days of overtaking, the number 40, the base', () => {
    expect([covered(30), covered(29), covered(20)]).toEqual([1, 0.5, 1 / 1024])
    expect([firstAhead(10), firstAhead(1000)]).toEqual([6, 14])
    expect(SOUGHT).toBe(40)
    expect([isNatural(2.71), isNatural(2.72), isNatural(2.7), isNatural(3)]).toEqual([true, true, false, false])
  })

  it('answers a guess by the day', () => {
    for (const [day, reply] of [[29, 'half'], [30, 'last'], [15, 'early'], [25, 'near']] as const) {
      const m = new ExponentialModel()
      m.point(day)
      expect(m.guess()).toMatchObject({ reply })
      expect(m.day).toBe(29)
    }
  })

  it('reports the goals', () => {
    const m = new ExponentialModel()
    m.show('race')
    m.run(14)
    m.mark()
    expect(m.done).toBe(false)
    m.pace(2)
    m.run(15)
    m.mark()
    expect(m.done).toBe(false)
    m.run(14)
    m.mark()
    expect(m.done).toBe(true)
    m.show('log')
    m.take(39)
    m.settle()
    expect(m.done).toBe(false)
    m.take(40)
    m.settle()
    expect(m.done).toBe(true)
    m.show('ruler')
    m.slide(12)
    m.read()
    expect(m.done).toBe(false)
    m.slide(8)
    m.read()
    expect(m.done).toBe(true)
    m.show('base')
    m.tune(2)
    m.fix()
    expect(m.done).toBe(false)
    m.tune(2.72)
    m.fix()
    expect(m.done).toBe(true)
  })
})
