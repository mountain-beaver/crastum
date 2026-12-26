import { describe, expect, it, vi } from 'vitest'
import { BOX, CAT, FIT, hundredths, IT, PIECES, row, SIZE, top, writing } from './math'
import { AttentionModel } from './model.svelte'

// Nothing here waits for a frame: the state is set before the picture moves.
vi.stubGlobal('requestAnimationFrame', () => 1)
vi.stubGlobal('cancelAnimationFrame', () => undefined)

const sum = (a: readonly number[]) => a.reduce((x, y) => x + y, 0)

describe('attention', () => {
  it('always shows shares that add up to one', () => {
    for (let w = 0; w < PIECES; w++) {
      for (const head of [0, 1, 2] as const) {
        expect(sum(row(w, 'big', head))).toBe(100)
        expect(sum(row(w, 'small', head))).toBe(100)
      }
      expect(sum(writing(w))).toBe(100)
      expect(writing(w).slice(w + 1).every((x) => x === 0)).toBe(true)
    }
    expect(hundredths([1, 1, 1])).toEqual([34, 33, 33])
  })

  it('moves «it» from the cat to the box with the last word, and not before it has seen that word', () => {
    expect(top(row(IT, 'big'))).toBe(CAT)
    expect(top(row(IT, 'small'))).toBe(BOX)
    expect(Math.abs(writing(IT)[CAT] - writing(IT)[BOX])).toBeLessThan(10)
  })

  it('lets only «it» and the last word move from the cat to the box', () => {
    const moved = Array.from({ length: PIECES }, (_, w) => w).filter((w) => top(row(w, 'big')) === CAT && top(row(w, 'small')) === BOX)
    expect(moved).toEqual([IT, SIZE])
  })

  it('computes the shares of the text from the question', () => {
    const m = new AttentionModel()
    m.show('ask')
    expect(m.scores).toEqual([1.5, 0.5, -1.5])
    expect(m.shares).toEqual([71, 26, 3])
    expect(m.mix[0]).toBeCloseTo(6.74, 2)
    m.ask([-0.5, 1])
    // The arrow counts where it is let go, not on the way.
    expect(m.done).toBe(false)
    m.settle()
    expect(m.mix[1]).toBeGreaterThan(m.mix[0])
    expect(m.done).toBe(true)
  })

  it('reports each goal only for what was asked', () => {
    const m = new AttentionModel()
    expect(m.guess('cat')).toMatchObject({ reply: 'cat' })
    m.show('look')
    m.pick(FIT)
    m.end('small')
    m.end('big')
    expect(m.done).toBe(false)
    m.pick(SIZE)
    expect(m.done).toBe(false)
    m.end('small')
    expect(m.done).toBe(true)
    m.show('score')
    m.ask([0, 0.5])
    m.settle()
    expect(m.done).toBe(false)
    m.ask([0.1, -0.1])
    m.settle()
    expect([m.shares, m.done]).toEqual([[34, 33, 33], true])
    m.show('later')
    m.pick(SIZE)
    expect(m.done).toBe(false)
    m.mask(true)
    expect(m.done).toBe(false)
    m.pick(CAT)
    expect(m.done).toBe(true)
    expect([writing(CAT)[CAT], writing(SIZE)]).toEqual([100, row(SIZE, 'big')])
    m.show('heads')
    m.pick(FIT)
    m.turnHead(1)
    expect(m.done).toBe(false)
    m.turnHead(2)
    expect(m.done).toBe(true)
  })
})
