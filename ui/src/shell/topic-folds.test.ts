import { describe, expect, it } from 'vitest'
import { readFolds, toggleFold } from './topic-folds'

const KNOWN = ['builtin', 'math', 'physics', 'cs'] as const

describe('topic folds', () => {
  it('reads the known ids and keeps their stored order', () => {
    expect(readFolds(['cs', 'builtin', 'math'], KNOWN)).toEqual(['cs', 'builtin', 'math'])
  })

  it('ignores malformed values, unknown ids and duplicates', () => {
    expect(readFolds(null, KNOWN)).toEqual([])
    expect(readFolds(undefined, KNOWN)).toEqual([])
    expect(readFolds('builtin', KNOWN)).toEqual([])
    expect(readFolds({ 0: 'math' }, KNOWN)).toEqual([])
    expect(readFolds([1, null, 'math', 'ghost', 'math', true, 'cs', {}], KNOWN)).toEqual(['math', 'cs'])
    expect(readFolds([], KNOWN)).toEqual([])
  })

  it('toggles one id without changing the input', () => {
    const start = ['math']
    expect(toggleFold(start, 'physics')).toEqual(['math', 'physics'])
    expect(toggleFold(start, 'math')).toEqual([])
    expect(toggleFold([], 'builtin')).toEqual(['builtin'])
    expect(start).toEqual(['math'])
  })
})
