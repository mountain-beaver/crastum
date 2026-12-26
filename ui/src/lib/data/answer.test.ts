// How answers read back in the recap and the attempts list (review 02, UX 1 and 2).
import { describe, expect, it } from 'vitest'
import { buildAnswer, describeAnswer, draftFromText, draftToText, emptyDraft, expectedText, givenText, sceneText } from './answer'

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

describe('typed text', () => {
  const spec = { kind: 'text', say: 'the article', lang: 'de' } as const

  it('is sent without the spaces around it, and not when empty', () => {
    expect(buildAnswer(spec, { ...emptyDraft(spec), text: '  der \n' })).toEqual({ ok: true, answer: { kind: 'text', text: 'der' } })
    expect(buildAnswer(spec, { ...emptyDraft(spec), text: 'die\tKollegin' })).toEqual({ ok: true, answer: { kind: 'text', text: 'die Kollegin' } })
    expect(buildAnswer(spec, { ...emptyDraft(spec), text: '   ' })).toEqual({ ok: false, error: 'error.answer.empty' })
  })

  it('is saved with a paused run and read back', () => {
    const d = { ...emptyDraft(spec), text: 'die Kollegin' }
    expect(draftFromText(spec, draftToText(d))).toEqual(d)
    expect(draftFromText(spec, '')).toEqual(emptyDraft(spec))
  })

  it('reads back as typed, and the key shows its first accepted answer', () => {
    const key = { kind: 'text', accept: ['könnten', 'koennten'], alt: ['würden'], say: 'können', lang: 'de', case_sensitive: false }
    expect(describeAnswer({ kind: 'text', text: 'würden' }, spec)).toBe('würden')
    expect(givenText({ kind: 'text', text: 'koennten' }, key)).toBe('koennten')
    expect(expectedText(key)).toBe('könnten')
    expect(expectedText({ kind: 'text' })).toBe('')
  })
})

describe('a number field', () => {
  it('goes to the core as typed; only a text without a digit stays on the page', () => {
    for (const kind of ['numeric', 'integer'] as const) {
      const spec = kind === 'numeric' ? { kind, unit: null } : { kind }
      for (const text of ['100 000', '100,000', '1.000', '1 000,5', '−3', '10 00', '1,2,3'])
        expect(buildAnswer(spec, { ...emptyDraft(spec), text: ` ${text} ` })).toEqual({ ok: true, answer: { kind, text } })
      for (const text of ['', '  ', 'abc', '−']) expect(buildAnswer(spec, { ...emptyDraft(spec), text }).ok).toBe(false)
      expect(describeAnswer({ kind, text: '-3' })).toBe('−3')
    }
  })
})
