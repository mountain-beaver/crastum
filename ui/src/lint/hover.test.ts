// E3 / I12: hover styles only behind @media (hover: hover), so they never stick on touch screens.
import { describe, expect, it } from 'vitest'
import { sourceFiles, stripComments, styleOf } from './files'

/** Selectors containing :hover that are not nested inside an @media (hover: hover) block. */
export function unguardedHover(css: string): string[] {
  const clean = stripComments(css)
  const stack: boolean[] = []
  const out: string[] = []
  let buf = ''
  for (const ch of clean) {
    if (ch === '{') {
      const head = buf.trim()
      const guarded = /^@media[^{]*\(\s*hover\s*:\s*hover\s*\)/.test(head)
      if (head.includes(':hover') && !head.startsWith('@') && !stack.some(Boolean)) out.push(head)
      stack.push(guarded)
      buf = ''
    } else if (ch === '}') {
      stack.pop()
      buf = ''
    } else if (ch === ';') {
      buf = ''
    } else buf += ch
  }
  return out
}

describe('hover guards', () => {
  it('detector', () => {
    expect(unguardedHover('a:hover { color: var(--x) }')).toEqual(['a:hover'])
    expect(unguardedHover('@media (hover: hover) { a:hover { color: var(--x) } }')).toEqual([])
    expect(unguardedHover('@media (hover: hover) and (pointer: fine) { .x { &:hover { a: b } } }')).toEqual([])
  })
  for (const file of sourceFiles(['.svelte', '.css'])) {
    it(file.rel, () => {
      expect(unguardedHover(styleOf(file)), `${file.rel}: wrap :hover rules in @media (hover: hover)`).toEqual([])
    })
  }
})
