import { describe, expect, it, vi } from 'vitest'
import { apart, cheeseShare, END, endOf, LIKELY, OPENING, ORDERS, pairs, ranked, run, spread, through } from './math'
import { STORY, TransformerModel } from './model.svelte'

// Nothing here waits for a frame: the state is set before the picture moves.
vi.stubGlobal('requestAnimationFrame', () => 1)
vi.stubGlobal('cancelAnimationFrame', () => undefined)

/** Every text the learner can write by choosing among the likely pieces. */
function texts(text: readonly number[] = OPENING): number[][] {
  if (text[text.length - 1] === END) return [[...text]]
  return run(text).next.flatMap((share, piece) => (share >= LIKELY ? texts([...text, piece]) : []))
}

describe('transformer', () => {
  it('writes only whole sentences, whichever likely pieces are chosen', () => {
    const all = texts()
    expect(all.map((t) => t.join(' ')).sort()).toEqual([
      '0 1 2 3 5 6 8', '0 1 2 3 5 7 8', '0 1 2 3 8', '0 1 2 4 5 6 8', '0 1 2 4 5 7 8', '0 1 2 4 8',
    ])
  })

  it('lets an earlier choice change what comes later', () => {
    expect(ranked(run([...OPENING, 3, 5]).next)[0]).toBe(6)
    expect(ranked(run([...OPENING, 4, 5]).next)[0]).toBe(7)
  })

  it('takes the largest share every time in the opening', () => {
    let text = [...OPENING]
    for (const piece of STORY) {
      expect(ranked(run(text).next)[0]).toBe(piece)
      text = [...text, piece]
    }
  })

  it('tells two orders apart only with places', () => {
    expect(apart(endOf(ORDERS[0], false), endOf(ORDERS[1], false))).toBeLessThan(1e-9)
    expect(apart(endOf(ORDERS[0], true), endOf(ORDERS[1], true))).toBeGreaterThan(1)
  })

  it('keeps pieces apart when a layer adds and merges them when it replaces', () => {
    expect(spread(through(6, false)[6])).toBeGreaterThan(2)
    expect(spread(through(4, true)[4])).toBeLessThan(0.1)
  })

  it('counts as the text says', () => {
    expect([pairs(10), pairs(20), pairs(21)]).toEqual([55, 210, 231])
    expect(cheeseShare(6, 2)).toBe(0.75)
  })

  it('reports each goal only for what was asked', () => {
    const m = new TransformerModel()
    expect(m.guess('all')).toMatchObject({ reply: 'all' })
    m.show('loop')
    for (const piece of [3, 5, 6, END]) m.choose(piece)
    expect([m.ended, m.done]).toEqual([true, false])
    m.restart()
    for (const piece of [4, 5, 7, END]) m.choose(piece)
    expect(m.done).toBe(true)
    m.show('order')
    expect(m.done).toBe(false)
    m.place(false)
    expect(m.done).toBe(true)
    m.show('add')
    m.setLayers(6)
    expect(m.done).toBe(false)
    m.setReplace(true)
    expect(m.done).toBe(true)
    m.show('grow')
    m.stretch(30)
    m.rest()
    expect(m.done).toBe(false)
    m.stretch(21)
    m.rest()
    expect(m.done).toBe(true)
    m.show('likely')
    m.stock(6, 3)
    expect(m.done).toBe(false)
    m.stock(6, 2)
    expect(m.done).toBe(true)
  })
})
