import { describe, expect, it } from 'vitest'
import { phaseAt, REST, TURN } from './rest'

describe('a picture that comes to rest', () => {
  it('stops after whole turns, on the frame it began with', () => {
    expect(phaseAt(0)).toBe(1)
    expect(phaseAt(REST)).toBeCloseTo(1 + 4 * Math.PI, 9)
    expect(phaseAt(REST * 3)).toBe(phaseAt(REST))
  })
  it('keeps its pace first and slows down without a jerk', () => {
    const pace = (ms: number) => phaseAt(ms + 1) - phaseAt(ms)
    expect(pace(TURN)).toBeCloseTo(1 / 650, 9)
    expect(pace(1.5 * TURN)).toBeCloseTo(1 / 650, 5)
    expect(pace(2 * TURN)).toBeCloseTo(1 / 1300, 5)
    expect(pace(REST - 1)).toBeCloseTo(0, 5)
  })
})
