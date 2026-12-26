import { describe, expect, it } from 'vitest'
import { gapChars, insertAt, isGerman, letterOf, splitGap } from './typed'

describe('splitGap', () => {
  it('takes exactly one run of two or more underscores', () => {
    expect(splitGap('Ich helfe ___ neuen Kollegin.')).toEqual({ before: 'Ich helfe ', after: ' neuen Kollegin.' })
    expect(splitGap('___ Sie mir helfen?')).toEqual({ before: '', after: ' Sie mir helfen?' })
    expect(splitGap('It prints __')).toEqual({ before: 'It prints ', after: '' })
  })

  it('leaves a prompt without one gap alone', () => {
    expect(splitGap('What is the word?')).toBeNull()
    expect(splitGap('a_b and $x_1$')).toBeNull()
    expect(splitGap('___ and ___')).toBeNull()
    expect(splitGap('__init__')).toBeNull()
  })
})

describe('German letters', () => {
  it('are offered for German only', () => {
    expect([isGerman('de'), isGerman('de-AT'), isGerman('en'), isGerman(null)]).toEqual([true, true, false, false])
  })

  it('are capitals with Shift, except ß', () => {
    expect(['ä', 'ö', 'ü', 'ß'].map((l) => letterOf(l, true))).toEqual(['Ä', 'Ö', 'Ü', 'ß'])
    expect(letterOf('ä', false)).toBe('ä')
  })

  it('replace the selection and leave the cursor after the letter', () => {
    expect(insertAt('Kln', 1, 1, 'ö')).toEqual({ text: 'Köln', caret: 2 })
    expect(insertAt('Kxxn', 1, 3, 'öl')).toEqual({ text: 'Köln', caret: 3 })
    expect(insertAt('', 0, 0, 'Ü')).toEqual({ text: 'Ü', caret: 1 })
  })
})

describe('gapChars', () => {
  it('follows the text and keeps a minimum', () => {
    expect(gapChars('')).toBe(6)
    expect(gapChars('der')).toBe(6)
    expect(gapChars('Entschuldigung')).toBe(15)
  })
})
