import { describe, expect, it, vi } from 'vitest'
import { add, sub, type Vec } from '../vectors/plane'
import { COUNTS, cosine, distance, GLIM, HIGH, landing, mouse, nearest, PLACES, STEP, WIDE } from './math'
import { ALIKE, FAR, MapModel } from './model.svelte'

// Nothing here waits for a frame: the state is set before the picture moves.
vi.stubGlobal('requestAnimationFrame', () => 1)
vi.stubGlobal('cancelAnimationFrame', () => undefined)

const like = (a: Vec, b: Vec) => Number((cosine(a, b) ?? NaN).toFixed(2))

describe('embeddings', () => {
  it('gives the numbers of the texts', () => {
    expect([like(mouse(0.5), COUNTS.hamster), like(mouse(0.5), COUNTS.keyboard)]).toEqual([0.8, 0.8])
    expect(like(GLIM, COUNTS.cat)).toBeGreaterThan(0.99)
    expect(like(GLIM, COUNTS.bus)).toBeLessThan(0.5)
    expect(cosine([0, 0], COUNTS.cat)).toBeNull()
  })

  it('reads the right word at the end of each step', () => {
    for (const [from, to] of [['dog', 'puppy'], ['horse', 'foal'], ['sheep', 'wool']] as const) {
      expect(nearest(landing(from), ['cat', 'kitten', from]), from).toBe(to)
    }
    expect(distance(landing('horse'), PLACES.foal)).toBeGreaterThan(0)
    expect(add(PLACES.cat, STEP)).toEqual(PLACES.kitten)
    for (const p of Object.values(PLACES)) expect(p[0] <= WIDE && p[1] <= HIGH).toBe(true)
  })

  it('keeps every far and alike place nearer to the moped than to the cat', () => {
    let places = 0
    for (let x = 0; x <= WIDE; x += 0.5) {
      for (let y = 0; y <= HIGH; y += 0.5) {
        if ((cosine([x, y], COUNTS.cat) ?? 0) < ALIKE || distance([x, y], COUNTS.cat) < FAR) continue
        places++
        expect(distance([x, y], COUNTS.moped)).toBeLessThan(distance([x, y], COUNTS.cat))
      }
    }
    expect(places).toBeGreaterThan(2)
  })

  it('reports the goals', () => {
    const m = new MapModel()
    expect(m.guess('letters')).toMatchObject({ reply: 'letters' })
    m.show('company')
    m.move([3, 2])
    expect(m.done).toBe(false)
    m.move([3.1, 0.9])
    expect([m.point, m.done]).toEqual([GLIM, true])

    m.show('angle')
    m.move([8, 2.5])
    expect(m.done).toBe(false)
    m.move([2, 0.5])
    expect([like(m.point, COUNTS.cat), m.done]).toEqual([1, true])

    m.show('steps')
    m.move(landing('horse'))
    expect([m.closest, m.done]).toEqual(['foal', false])
    m.startFrom('sheep')
    expect(m.point).toEqual(PLACES.sheep)
    m.move(landing('sheep'))
    expect([m.closest, m.done]).toEqual(['wool', true])

    m.show('texts')
    m.read(0.3)
    m.settle()
    expect(m.done).toBe(false)
    m.read(0.5)
    // Sliding over the middle is not finding it.
    expect(m.done).toBe(false)
    m.settle()
    expect(m.done).toBe(true)
  })

  it('reaches the goals with the arrow keys and stays on the map', () => {
    const m = new MapModel()
    m.show('company')
    m.nudge(-6, -8)
    expect(m.done).toBe(true)
    m.nudge(-10000, -10000)
    expect(m.point).toEqual([0, 0])
    expect(m.toCat).toBeNull()

    m.show('steps')
    const [dx, dy] = sub(landing('horse'), m.point)
    m.nudge(dx / 0.25, dy / 0.25)
    expect([...m.found]).toEqual(['horse'])
  })

  it('puts a scene back to its beginning', () => {
    const m = new MapModel()
    m.show('steps')
    m.startFrom('sheep')
    m.move(landing('sheep'))
    m.show('texts')
    m.read(1)
    m.show('steps')
    expect([m.from, m.point, m.found.size, m.computer, m.done]).toEqual(['horse', PLACES.horse, 0, 0, false])
  })
})
