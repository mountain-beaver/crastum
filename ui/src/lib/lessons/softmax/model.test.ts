import { describe, expect, it, vi } from 'vitest'
import { softmax, tally, throws } from './math'
import { BASE, DRAWS, HIGH, LOW, SoftmaxModel, WANTED } from './model.svelte'

// Nothing here waits for a frame: the state is set before the picture moves.
vi.stubGlobal('requestAnimationFrame', () => 1)
vi.stubGlobal('cancelAnimationFrame', () => undefined)

const percent = (p: number) => Math.round(p * 1000) / 10

describe('softmax', () => {
  it('gives the numbers of the texts', () => {
    expect(softmax(BASE).map(percent)).toEqual([64.4, 23.7, 8.7, 3.2])
    // Ten more for everyone, and the same shares.
    softmax(BASE.map((s) => s + 10)).forEach((p, i) => expect(p).toBeCloseTo(softmax(BASE)[i], 12))
    const [a, b] = softmax([1, -1, 4])
    expect(a / b).toBeCloseTo(Math.exp(2), 9)
    softmax([6, 4, 2, 0], 2).forEach((p, i) => expect(p).toBeCloseTo(softmax(BASE)[i], 12))
    expect(softmax([1000, 0])).toEqual([1, 0])
  })

  it('draws each word about as often as its share', () => {
    const shares = softmax(BASE)
    const counts = tally(shares, throws(3, 20000))
    counts.forEach((n, i) => expect(Math.abs(n / 20000 - shares[i])).toBeLessThan(0.02))
  })

  it('reports the goals', () => {
    const m = new SoftmaxModel()
    expect(m.guess('even')).toMatchObject({ reply: 'even' })
    m.show('shares')
    for (const i of [0, 1, 2]) m.setScore(i, -1)
    m.settle()
    expect(m.done).toBe(false)
    m.setScore(3, -1)
    // Passing over the place is not leaving the score there.
    expect(m.done).toBe(false)
    m.settle()
    expect(m.done).toBe(true)

    m.show('difference')
    m.setScore(0, 1)
    m.setScore(1, -1)
    m.settle()
    expect(m.done).toBe(false)
    m.setScore(1, -3)
    m.setScore(0, -1)
    m.settle()
    expect([m.done, Number(m.ratio.toFixed(2))]).toEqual([true, 7.39])

    m.show('temperature')
    m.setTemperature(2)
    expect(m.done).toBe(false)
    ;[6, 4, 2].forEach((s, i) => m.setScore(i, s))
    m.settle()
    expect(m.done).toBe(true)

    m.show('draw')
    m.takeTop()
    expect([m.counts, m.taken, m.done]).toEqual([[DRAWS, 0, 0, 0], 0, false])
    m.setTemperature(10)
    expect(m.counts).toBeNull()
    for (let i = 0; i < 20 && !m.done; i++) m.draw()
    expect(m.done).toBe(true)
    expect(m.counts![3]).toBeGreaterThanOrEqual(WANTED)
  })

  it('moves all scores together as far as the scale goes', () => {
    const m = new SoftmaxModel()
    m.show('difference')
    for (let i = 0; i < 20; i++) m.shift(1)
    expect([m.canRaise, Math.max(...m.scores), m.ratio.toFixed(2)]).toEqual([false, HIGH, '2.72'])
    for (let i = 0; i < 20; i++) m.shift(-1)
    expect([m.canLower, Math.min(...m.scores)]).toEqual([false, LOW])
  })

  it('reaches the goals of the scores with the arrow keys', () => {
    const m = new SoftmaxModel()
    m.show('shares')
    for (let i = 0; i < 4; i++) while (m.scores[i] > -0.5) m.setScore(i, m.scores[i] - 0.5)
    m.settle()
    expect(m.done).toBe(true)
  })

  it('puts a scene back to its beginning', () => {
    const m = new SoftmaxModel()
    m.show('draw')
    m.setTemperature(8)
    m.draw()
    m.show('shares')
    expect([m.t, m.counts, m.taken, m.done, m.scores]).toEqual([1, null, null, false, BASE])
  })
})
