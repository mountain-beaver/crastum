// How answers read back in the recap and the attempts list (review 02, UX 1 and 2).
import { describe, expect, it } from 'vitest'
import { describeAnswer, expectedText, givenText, sceneText } from './answer'

describe('answers read back', () => {
  it('names the keys of a recap answer by the options of the answer key', () => {
    const keyed = { kind: 'keyed_choice', options: [{ key: 'a', text: 'y = x' }, { key: 'b', text: 'y = 2x − 1' }], correct: 'b' }
    expect(givenText({ kind: 'choice', key: 'a' }, keyed)).toBe('y = x')
    expect(expectedText(keyed)).toBe('y = 2x − 1')
    const multi = { kind: 'multi_select', options: [{ key: 'a150', text: '150°' }, { key: 'a390', text: '390°' }, { key: 'a30', text: '30°' }], correct: ['a30'] }
    expect(givenText({ kind: 'multi_select', keys: ['a150', 'a390'] }, multi)).toBe('150°, 390°')
    const seq = { kind: 'sequence', items: [{ key: 'middle', text: 'Look at the middle' }, { key: 'discard', text: 'Drop a half' }], order: ['middle', 'discard'] }
    expect(givenText({ kind: 'sequence', keys: ['discard', 'middle'] }, seq)).toBe('Drop a half → Look at the middle')
    // An unknown key is shown as it is rather than dropped.
    expect(givenText({ kind: 'choice', key: 'zz' }, keyed)).toBe('zz')
  })

  it('names scene values as the explorer does, in the learner units', () => {
    expect(sceneText('slope', [4, 1])).toBe('m = 2 · b = 1')
    expect(sceneText('parabola', [2, 2, -1])).toBe('h = 2 · k = −1')
    expect(sceneText('sine', [90], { symbol: 'θ', unit: '°' })).toBe('θ = 90°')
    expect(sceneText('ohm', [12], { symbol: 'U', unit: ' V' })).toBe('U = 12 V')
    const ctx = { topic: 'slope' }
    expect(expectedText({ kind: 'scene', goal: { kind: 'line', values: [4, 1] } }, ctx)).toBe('m = 2 · b = 1')
    expect(describeAnswer({ kind: 'line', values: [6, -1] } as never, undefined, ctx)).toBe('m = 3 · b = −1')
  })
})
