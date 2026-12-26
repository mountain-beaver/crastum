// The two sample models: every goal can be reached, nothing reports one by itself, and the maths
// behind the pictures agrees with the numbers in the texts.
import { describe, expect, it, vi } from 'vitest'
import { descend, descendMap, isStraight, BOWL, VALLEYS } from './gradient-descent/math'
import { DescentModel } from './gradient-descent/model.svelte'
import { SlopeModel } from './derivative/model.svelte'
import { LESSON_IDS, lessonOf } from './registry'

// Nothing here waits for a frame: the state is set before the picture moves.
vi.stubGlobal('requestAnimationFrame', () => 1)
vi.stubGlobal('cancelAnimationFrame', () => undefined)

describe('every model', () => {
  it.each(LESSON_IDS)('%s starts each section without its goal and can be stopped', async (id) => {
    const lesson = (await lessonOf(id).load()).default
    const model = lesson.createModel()
    for (const { id: section } of lesson.sections) {
      model.show(section)
      expect(model.done, section).toBe(false)
    }
    model.show('no-such-section')
    model.stop()
  })
})

describe('gradient descent', () => {
  it('behaves on w² as the text says: below 1 it arrives, at 1 it swings, above 1 it is gone', () => {
    const end = (eta: number) => Math.abs(descend(BOWL, -2.6, eta).at(-1)!)
    expect(end(0.1)).toBeLessThan(0.1)
    expect(end(0.5)).toBeLessThan(1e-9)
    expect(end(1)).toBeCloseTo(2.6, 9)
    expect(end(1.1)).toBeGreaterThan(6)
  })

  it('has its deepest valley on the left and ends in the nearest one', () => {
    expect(VALLEYS.f(-2.05)).toBeLessThan(VALLEYS.f(1.9) - 0.8)
    expect(descend(VALLEYS, 2.6, 0.14).at(-1)!).toBeGreaterThan(1.5)
    expect(descend(VALLEYS, -0.4, 0.14).at(-1)!).toBeLessThan(-1.5)
  })

  it('goes straight only along an axis of the ravine', () => {
    expect(isStraight(descendMap(-3.4, 0, 0.21))).toBe(true)
    expect(isStraight(descendMap(-3.4, 1.8, 0.21))).toBe(false)
    expect(isStraight(descendMap(0, 1.8, 0.21))).toBe(false)
  })

  it('reports the goals', () => {
    const m = new DescentModel()
    m.show('rule')
    for (let i = 0; i < 12; i++) m.stepOnce()
    expect(m.done).toBe(true)
    m.show('size')
    m.run()
    expect(m.done).toBe(false)
    m.setEta(1.1)
    m.run()
    expect(m.done).toBe(true)
    m.show('map')
    m.run()
    expect(m.done).toBe(false)
    m.dragMap(-3, 0.03)
    m.run()
    expect(m.done).toBe(true)
    m.show('valleys')
    m.run()
    expect(m.done).toBe(false)
    m.drag(-0.6)
    m.run()
    expect(m.done).toBe(true)
    m.play.at = m.path.length - 1
    m.play.stop()
    expect(m.escaped).toBe(false)
  })
})

describe('the derivative', () => {
  it('reports the goals', () => {
    const m = new SlopeModel()
    m.show('secant')
    m.bring(0.5)
    expect(m.done).toBe(false)
    m.bring(0.05)
    expect(m.done).toBe(true)
    m.show('zoom')
    m.magnify(1)
    expect(m.done).toBe(true)
    m.show('trace')
    m.trace(-1.02)
    expect(m.slope).toBe(0)
    expect(m.done).toBe(true)
    m.show('corner')
    m.cross(1)
    expect(m.done).toBe(false)
    m.cross(-1)
    expect([m.slope, m.done]).toEqual([-1, true])
  })

  it('reaches every goal with the arrow keys', () => {
    const m = new SlopeModel()
    m.show('secant')
    for (let i = 0; i < 40; i++) m.nudge(-1)
    expect(m.done).toBe(true)
    expect(m.h).toBeGreaterThan(0)
  })

  it('answers a guess by how it was wrong', () => {
    for (const [lean, reply] of [[1, 'flat'], [4.2, 'close'], [8, 'steep']] as const) {
      const m = new SlopeModel()
      m.turn(lean)
      expect(m.guess()).toMatchObject({ reply })
    }
  })
})
