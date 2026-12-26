import { describe, expect, it, vi } from 'vitest'
import { borders, CLOUD, collapse, CROSS, FIRST, layered, lit, onSide, PART_A, PART_B, rect, slanted, sumOf, total, zeroLine, answer, type Neuron } from './math'
import { NeuronModel, SWEEP } from './model.svelte'

// Nothing here waits for a frame: the state is set before the picture moves.
vi.stubGlobal('requestAnimationFrame', () => 1)
vi.stubGlobal('cancelAnimationFrame', () => undefined)

const steps = (from: number, to: number, by: number) => Array.from({ length: Math.round((to - from) / by) + 1 }, (_, i) => from + i * by)

describe('a neuron', () => {
  it('never splits the crosswise points, and splits the cloud only with a bias', () => {
    const tried = steps(-3, 3, 0.5).flatMap((a) => steps(-3, 3, 0.5).flatMap((b) => steps(-4, 4, 0.5).map((c): Neuron => [a, b, c])))
    expect(Math.max(...tried.map((n) => onSide(CROSS, (p) => answer(n, p))))).toBe(3)
    const full = tried.filter((n) => onSide(CLOUD, (p) => answer(n, p)) === total(CLOUD))
    expect(full.length).toBeGreaterThan(0)
    expect(full.every(([, , c]) => c !== 0)).toBe(true)
  })

  it('writes two layers without a bend as one neuron', () => {
    const mix: Neuron = [2, -1, 1]
    for (const p of [[0, 0], [1.5, -2], [-3, 0.5]] as const) expect(sumOf(collapse(PART_A, PART_B, mix), p)).toBeCloseTo(sumOf(mix, [sumOf(PART_A, p), sumOf(PART_B, p)]), 9)
  })

  it('solves the crosswise points with two neurons and a third', () => {
    const say = layered(slanted(-1), slanted(1), [1, -1, -0.5])
    expect(onSide(CROSS, say)).toBe(total(CROSS))
    expect(lit(slanted(-1), slanted(1), [1, -1, -0.5], rect([-3, 3], [-3, 3]))).toHaveLength(1)
    expect(borders(slanted(-1), slanted(1), [1, -1, -0.5], [-3, 3], [-3, 3])).toHaveLength(2)
  })

  it('draws no line without weights and a segment with them', () => {
    expect(zeroLine([0, 0, 1], [-3, 3], [-3, 3])).toBeNull()
    for (const p of zeroLine(FIRST, [-3, 3], [-3, 3])!) expect(sumOf(FIRST, p)).toBeCloseTo(0, 9)
  })
})

describe('the neuron model', () => {
  it('answers the guess by sweeping a line that never gets all four', () => {
    const m = new NeuronModel()
    expect(m.guess('yes')).toMatchObject({ reply: 'yes' })
    for (let i = 0; i <= SWEEP * 4; i++) {
      m.play.at = i / 4
      expect(m.right).toBeLessThanOrEqual(3)
    }
    expect(m.right).toBe(3)
  })

  it('wants three different zeros of the sum', () => {
    const m = new NeuronModel()
    m.show('sum')
    m.moveProbe(0, 1)
    m.moveProbe(0, 1.5)
    m.moveProbe(0, 1)
    expect([m.zeros.length, m.done]).toEqual([1, false])
    m.moveProbe(0.5, 0)
    m.moveProbe(1, -1)
    expect([m.zeros.length, m.done]).toEqual([3, true])
  })

  it('reaches the zeros with the arrow keys', () => {
    const m = new NeuronModel()
    m.show('sum')
    for (let i = 0; i < 4; i++) m.nudgeProbe(-1, 0)
    expect(m.sum).toBe(0)
    m.nudgeProbe(1, 0)
    m.nudgeProbe(0, -1)
    m.nudgeProbe(0, -1)
    m.nudgeProbe(1, 0)
    m.nudgeProbe(0, -1)
    m.nudgeProbe(0, -1)
    expect([m.zeros.length, m.done]).toEqual([3, true])
  })

  it('reports the goals of the other sections', () => {
    const m = new NeuronModel()
    m.show('turn')
    m.setKnob(1, 1)
    expect(m.done).toBe(false)
    m.setKnob(2, -2)
    expect([m.right, m.done]).toEqual([total(CLOUD), true])
    m.show('bend')
    expect(m.one).toEqual([0, 2, -2])
    m.setMix(1, 1)
    expect([m.one, m.done]).toEqual([[2, 0, 0], false])
    m.rest()
    expect(m.done).toBe(true)
    m.show('sum')
    m.show('bend')
    m.setBent(true)
    m.setMix(1, 1)
    m.rest()
    expect(m.done).toBe(false)
    m.setBent(false)
    expect(m.done).toBe(true)
    m.show('three')
    expect(m.done).toBe(false)
    m.moveLine(0, -1)
    m.moveLine(1, 1)
    expect(m.done).toBe(false)
    m.setThird(1, -1)
    expect([m.right, m.done]).toEqual([4, true])
  })

  it('starts every section afresh', () => {
    const m = new NeuronModel()
    m.show('turn')
    m.setKnob(0, 3)
    m.show('bend')
    m.show('turn')
    expect([m.knobs, m.done, m.touched]).toEqual([[1, -1, 0], false, false])
  })
})
