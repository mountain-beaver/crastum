import { describe, expect, it, vi } from 'vitest'
import { again, counts, PEOPLE, posterior, real } from './math'
import { people } from './crowd'
import { BayesModel } from './model.svelte'

// Nothing here waits for a frame: the state is set before the picture moves.
vi.stubGlobal('requestAnimationFrame', () => 1)
vi.stubGlobal('cancelAnimationFrame', () => undefined)

describe("Bayes' rule", () => {
  it('reports the goals', () => {
    const m = new BayesModel()
    m.show('crowd')
    m.turn({ rare: 200 })
    expect(m.done).toBe(false)
    m.turn({ rare: 10 })
    m.test()
    expect(m.done).toBe(false)
    m.turn({ miss: 0 })
    expect([m.counts.found, m.counts.false, m.done]).toEqual([10, 99, false])
    m.turn({ alarm: 0 })
    expect(m.done).toBe(true)
    m.show('formula')
    expect([m.tested, m.done]).toEqual([true, false])
    m.turn({ rare: 100 })
    expect([m.after, m.done]).toEqual([0.5, true])
    m.show('again')
    m.retest()
    expect([m.afterTwo, m.done]).toEqual([0.9, false])
    m.turn({ rare: 12 })
    expect([m.after, m.afterTwo, m.done]).toEqual([0.1, 0.5, true])
    m.show('reverse')
    m.turn({ rare: 500, miss: 0, alarm: 0 })
    expect(m.done).toBe(false)
    m.turn({ miss: 10, alarm: 10 })
    expect([m.catches, m.after, m.done]).toEqual([0.9, 0.9, true])
  })

  it('tests nobody before the guess and remembers it after', () => {
    const m = new BayesModel()
    expect(m.tested).toBe(false)
    m.guess('low')
    m.show('crowd')
    expect(m.tested).toBe(false)
    m.show('start')
    expect(m.tested).toBe(true)
  })

  it('counts a thousand whole people, the same as the text says', () => {
    const c = counts({ rare: 10, miss: 10, alarm: 10 })
    expect(c).toEqual({ sick: 10, found: 9, missed: 1, false: 99, clear: 891 })
    expect(real(c.found, c.false)).toBeCloseTo(posterior(0.01, 0.9, 0.1), 3)
    expect(real(9, 99)).toBeCloseTo(0.083, 3)
    for (const rare of [1, 12, 137, 500]) {
      const knobs = { rare, miss: 7, alarm: 13 }
      const all = people(counts(knobs), again(counts(knobs), knobs))
      expect(all).toHaveLength(PEOPLE)
      // Nobody stands on another's place, in any of the three arrangements.
      expect(new Set(all.map((p) => p.one)).size).toBe(PEOPLE)
      expect(new Set(all.map((p) => p.two.join())).size).toBe(PEOPLE)
      expect(new Set(all.map((p) => p.three.join())).size).toBe(PEOPLE)
    }
  })
})
