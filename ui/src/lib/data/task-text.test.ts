// Other numbers are promised only for a task that has another version (D-113).
import { describe, expect, it } from 'vitest'
import { commonOther, otherOf, plainTable, returnTail } from './task-text'

describe('otherOf', () => {
  const integer = { kind: 'integer' } as const

  it('promises nothing for a task with one version, or one not known yet', () => {
    expect(otherOf({ prompt: '2 + 2 = ?', input: integer })).toBeNull()
    expect(otherOf({ varies: false, prompt: '2 + 2 = ?', input: integer })).toBeNull()
    expect(otherOf(null)).toBeNull()
  })

  it('says numbers for a task with figures, and an example for a text task', () => {
    expect(otherOf({ varies: true, prompt: '2 + 2 = ?', input: integer })).toBe('numbers')
    expect(otherOf({ varies: true, prompt: 'Ich helfe ___ Kollegin (1).', input: { kind: 'text', say: 'x', lang: 'de' } })).toBe('example')
    expect(otherOf({ varies: true, prompt: 'Which came first?', input: { kind: 'choice', options: [] } })).toBe('example')
  })
})

describe('the words of the promise', () => {
  it('speaks for several tasks only when they agree', () => {
    expect(commonOther(['numbers', 'numbers'])).toBe('numbers')
    expect(commonOther(['numbers', null])).toBeNull()
    expect(commonOther(['numbers', 'example'])).toBeNull()
    expect(commonOther([])).toBeNull()
  })

  it('ends the sentence, or leaves it as it was', () => {
    expect(returnTail('numbers')).toBe(' with other numbers')
    expect(returnTail('example')).toBe(' with another example')
    expect(returnTail(null)).toBe('')
  })
})

describe('plainTable', () => {
  it('shows the words of the marks only', () => {
    const table = { caption: '[[1:Height]]', columns: ['[[2:angle]]', 'y'], rows: [['[[1:30]]', null]] }
    expect(plainTable(table)).toEqual({ caption: 'Height', columns: ['angle', 'y'], rows: [['30', null]] })
  })
})
