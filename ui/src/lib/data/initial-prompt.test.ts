// The stored first question is never cut below what the field accepts.
import { describe, expect, it } from 'vitest'
import { MAX_PROMPT, asInitialPrompt } from './initial-prompt'

describe('asInitialPrompt', () => {
  it('keeps a question at the limit in characters, not in UTF-16 units', () => {
    const text = '🙂'.repeat(MAX_PROMPT)
    expect(asInitialPrompt({ text })?.text).toBe(text)
    expect(asInitialPrompt({ text: `${text}x` })?.text).toBe(text)
  })

  it('drops what is not a question', () => {
    for (const v of [null, 'x', {}, { text: 7 }, { text: '  ' }]) expect(asInitialPrompt(v)).toBeUndefined()
  })
})
