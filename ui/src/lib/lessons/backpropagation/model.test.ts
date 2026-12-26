import { describe, expect, it, vi } from 'vitest'
import { after, backward, BEGIN, forward, fork, KNOBS, nudge, ORDER, steps, strongest, survives, type Knobs, type Slot } from './math'
import { BackModel, RATE, W1_MAX, W1_STEP } from './model.svelte'

// Nothing here waits for a frame: the state is set before the picture moves.
vi.stubGlobal('requestAnimationFrame', () => 1)
vi.stubGlobal('cancelAnimationFrame', () => undefined)

/** The loss when one value inside the network is moved, everything after it run again. */
function moved(knobs: Knobs, slot: Slot, by: number): number {
  const run = forward(knobs)
  if (slot === 'w1' || slot === 'b' || slot === 'w2') return forward({ ...knobs, [slot]: knobs[slot] + by }).loss
  const h = slot === 'a' ? Math.max(0, run.a + by) : slot === 'h' ? run.h + by : run.h
  const y = slot === 'y' ? run.y + by : knobs.w2 * h
  return (y - 4) ** 2
}

describe('the network of the lesson', () => {
  it('has the numbers the pictures show', () => {
    expect(forward(BEGIN)).toEqual({ a: 2, h: 2, y: 1, loss: 9 })
    expect(backward(BEGIN)).toEqual({ y: -6, w2: -12, h: -3, a: -3, w1: -6, b: -3 })
    expect(KNOBS.map((k) => Number(nudge(BEGIN, k).slope.toFixed(3)))).toEqual([-5.999, -3, -11.996])
    expect(strongest(BEGIN)).toBe('w2')
  })

  it.each([BEGIN, { w1: -0.3, b: 2, w2: -1.5 }, { w1: -1.5, b: -1, w2: 0.5 }] as const)('finds backwards what a numeric nudge finds: %o', (knobs) => {
    const slopes = backward(knobs)
    for (const slot of ORDER) expect((moved(knobs, slot, 1e-6) - moved(knobs, slot, -1e-6)) / 2e-6, slot).toBeCloseTo(slopes[slot], 4)
  })

  it('offers the factor each slope was made with', () => {
    const slopes = backward(BEGIN)
    const from: Partial<Record<Slot, Slot>> = { w2: 'y', h: 'y', a: 'h', w1: 'a', b: 'a' }
    for (const step of steps(BEGIN)) {
      const [right, wrong] = step.right === 0 ? step.choices : [step.choices[1], step.choices[0]]
      const value = from[step.slot] ? slopes[from[step.slot]!] * right.value : right.value
      expect(value, step.slot).toBeCloseTo(slopes[step.slot], 9)
      expect(wrong.value, step.slot).not.toBe(right.value)
    }
  })

  it('adds what comes back along two roads', () => {
    for (const w3 of [-2, -0.5, 0, 1, 1.5]) {
      const nudged = (dh: number) => ((0.5 + w3) * (2 + dh) - 4) ** 2
      expect((nudged(1e-6) - nudged(-1e-6)) / 2e-6).toBeCloseTo(fork(w3).dh, 4)
    }
  })

  it('keeps a slope through ten links only for rates near 1', () => {
    expect(after(0.25, 10)).toBeLessThan(1e-6)
    const good = Array.from({ length: Math.round((RATE.max - RATE.min) / RATE.step) + 1 }, (_, i) => Number((RATE.min + i * RATE.step).toFixed(2))).filter(survives)
    expect(good).toEqual([0.95, 1, 1.05])
  })
})

describe('the backpropagation model', () => {
  it('counts a run for every nudge and then asks for the strongest knob', () => {
    const m = new BackModel()
    m.show('nudge')
    m.knob('w2')
    m.knob('w2')
    expect([m.runs, m.all]).toEqual([2, false])
    m.knob('w1')
    m.knob('b')
    expect([m.runs, m.all, m.done]).toEqual([4, true, false])
    m.knob('w1')
    expect([m.missed, m.done]).toEqual(['w1', false])
    m.knob('w2')
    expect([m.missed, m.done, m.runs]).toEqual([null, true, 4])
  })

  it('opens slopes only for the right factor', () => {
    const m = new BackModel()
    m.show('back')
    for (const step of steps(BEGIN)) {
      m.choose(step.right === 0 ? 1 : 0)
      expect([m.mistake, m.done]).toEqual([true, false])
      m.choose(step.right)
      expect(m.mistake).toBe(false)
    }
    expect([m.opened, m.done]).toEqual([ORDER.length, true])
    m.compare()
    m.again()
    expect([m.opened, m.checked]).toEqual([0, false])
  })

  it('reports the goals of the other sections', () => {
    const m = new BackModel()
    m.show('meet')
    m.setW3(1.5)
    m.rest()
    expect([m.two.loss, m.done]).toEqual([0, false])
    m.setW3(-0.5)
    expect(m.done).toBe(false)
    m.rest()
    expect([m.two.dh, m.two.loss, m.done]).toEqual([0, 16, true])
    m.show('closed')
    m.setW1(0.6)
    expect(m.done).toBe(false)
    m.setW1(W1_MAX - 4 * W1_STEP)
    expect([m.run.h, m.done]).toEqual([0, true])
    expect(Object.values(backward(m.knobs)).slice(3)).toEqual([0, 0, 0])
    expect(backward(m.knobs).w2).toBeCloseTo(0, 9)
    m.show('vanish')
    m.setRate(0.9)
    m.rest()
    expect(m.done).toBe(false)
    m.setRate(1.05)
    m.rest()
    expect(m.done).toBe(true)
  })

  it('shows all slopes after the guess and starts every section afresh', () => {
    const m = new BackModel()
    expect(m.known).toBe(0)
    expect(m.guess('each')).toMatchObject({ reply: 'each' })
    m.play.at = ORDER.length
    expect(m.known).toBe(ORDER.length)
    m.show('meet')
    m.setW3(-2)
    m.show('closed')
    m.show('meet')
    expect([m.w3, m.done]).toEqual([1, false])
  })
})
