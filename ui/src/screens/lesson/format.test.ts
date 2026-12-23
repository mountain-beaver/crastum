import { describe, expect, it } from 'vitest'
import { content } from '../../lib/bridge/content'
import { num, readoutLine, snap, wrongText } from './format'

describe('lesson number format (D35)', () => {
  it('uses the typographic minus and at most three decimals', () => {
    expect(num(-4)).toBe('−4')
    expect(num(Math.sin((55 * Math.PI) / 180))).toBe('0.819')
    expect(num(-0.0001)).toBe('0')
    expect(num(Math.sin(Math.PI))).toBe('0')
    expect(num(2.5)).toBe('2.5')
  })

  it('snaps slider values to their step and range', () => {
    expect(snap(55.4, 1, 0, 360)).toBe(55)
    expect(snap(-1.26, 0.5, -3, 3)).toBe(-1.5)
    expect(snap(400, 1, 0, 360)).toBe(360)
  })
})

describe('scene sample tables', () => {
  const at = (id: Parameters<typeof content.sceneState>[0], v: number) =>
    readoutLine(content.lesson(id).scene, content.sceneState(id, v))

  it('reads out every topic at its start value', () => {
    const got = Object.fromEntries(content.topics().map((t) => [t.id, at(t.id, t.range.start)]))
    expect(got).toEqual({
      sine: 'θ = 55° · sin θ = 0.819',
      parabola: 'h = −1 · V = (−1, 0)',
      slope: 'm = 1 · y(2) = 2',
      harmonic: 'φ = 35° · x/A = 0.574',
      ohm: 'U = 8 V · I = 2 A',
      'binary-search': 'n = 2 · N = 16',
      'powers-of-two': 'n = 3 · N = 8',
    })
  })

  it('gives the quarter-turn heights 0, 1, 0, −1, 0', () => {
    expect([0, 90, 180, 270, 360].map((d) => num(content.sceneState('sine', d).output))).toEqual(['0', '1', '0', '−1', '0'])
  })

  it('lists the current input as a table row exactly once', () => {
    for (const t of content.topics()) {
      const s = content.sceneState(t.id, t.range.start)
      expect(s.rows.filter((r) => r.current), t.id).toHaveLength(1)
      expect(s.rows.every((r) => r.values.length === content.lesson(t.id).scene.table.columns.length - 1), t.id).toBe(true)
    }
  })
})

describe('feedback after a wrong answer (review 02, correctness 3)', () => {
  it('names the sequence position the core reports (already counted from 1)', () => {
    expect(wrongText({ kind: 'check_position', position: 2 })).toBe('Check the item in position 2, then try again.')
    expect(wrongText({ kind: 'check_parameter', param: 'm2' })).toMatch(/\bm\b/)
  })
})
