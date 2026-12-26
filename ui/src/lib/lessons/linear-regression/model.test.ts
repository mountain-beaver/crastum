import { describe, expect, it, vi } from 'vitest'
import { CHILDREN, firstFailure, FIT, fitLine, squares } from './math'
import { GOOD, LIMIT_CM, LineModel } from './model.svelte'

// Nothing here waits for a frame: the state is set before the picture moves.
vi.stubGlobal('requestAnimationFrame', () => 1)
vi.stubGlobal('cancelAnimationFrame', () => undefined)

describe('linear regression', () => {
  it('has a best line that no nearby line beats, and breaks where the text says', () => {
    const best = squares(CHILDREN, FIT)
    for (const [dk, db] of [[0.1, 0], [-0.1, 0], [0, 1], [0, -1]]) expect(squares(CHILDREN, { k: FIT.k + dk, b: FIT.b + db })).toBeGreaterThan(best)
    expect(best).toBeLessThan(GOOD)
    expect(Math.round(FIT.k * 30 + FIT.b)).toBeGreaterThan(250)
    expect(firstFailure(LIMIT_CM)).toBe(17)
    expect(fitLine(CHILDREN.map(([x, y]) => [x, x === 7 ? y + 30 : y] as const)).k).toBeCloseTo(FIT.k, 9)
  })

  it('reaches every goal with the arrow keys', () => {
    const m = new LineModel()
    m.show('lay')
    for (let i = 0; i < 16; i++) m.nudgeEnd('left', -1)
    expect(m.done).toBe(false)
    for (let i = 0; i < 14; i++) m.nudgeEnd('right', 1)
    expect(m.done).toBe(true)
    m.show('knobs')
    m.setKnobs(6, 82)
    expect(m.done).toBe(false)
    m.setKnobs(6, 80)
    expect(m.done).toBe(true)
    m.show('best')
    for (let i = 0; i < 40; i++) m.nudgeChild('middle', 1)
    expect(m.done).toBe(false)
    m.putBack()
    for (let i = 0; i < 25; i++) m.nudgeChild('oldest', -1)
    expect(m.done).toBe(true)
    m.show('beyond')
    m.setAge(30)
    m.rest()
    expect(m.done).toBe(false)
    m.setAge(17)
    m.rest()
    expect(m.done).toBe(true)
  })
})
