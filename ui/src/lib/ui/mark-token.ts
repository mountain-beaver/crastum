// The Markdown token of a mark of linked meaning (meaning.ts).
import type { TokenizerThis, Tokens } from 'marked'

/** Longest formula looked for: openers without an end must not each scan the whole reply. */
export const MAX_TEX = 4000

// The marks `calm` left in the text. Both patterns and the brace search are anchored, so a reply
// full of openers is still read once.
const WORD_MARK = /^\[\[([1-3mfn]):([^[\]\n]+)\]\]/
const HL_MARK = /^\\hl[ \t]*\{[ \t]*([1-3])[ \t]*\}[ \t]*\{/

/** The only class names a mark can become, by the code after the per-call prefix. */
export const MARK_CLASSES: Record<string, string> = {
  l1: 'mk-link-1',
  l2: 'mk-link-2',
  l3: 'mk-link-3',
  gm: 'mk-gender-m',
  gf: 'mk-gender-f',
  gn: 'mk-gender-n',
}

export function tokenizeMark(this: TokenizerThis, src: string): Tokens.Generic | undefined {
  let raw = ''
  let kind = ''
  let inner = ''
  const word = WORD_MARK.exec(src)
  if (word) {
    ;[raw, kind, inner] = word
  } else {
    const hl = HL_MARK.exec(src)
    if (!hl) return undefined
    const end = Math.min(src.length, hl[0].length + MAX_TEX)
    for (let i = hl[0].length, depth = 0; i < end; i++) {
      if (src[i] === '\\') i++
      else if (src[i] === '{') depth++
      else if (src[i] === '}') {
        if (depth-- > 0) continue
        raw = src.slice(0, i + 1)
        kind = hl[1]
        inner = src.slice(hl[0].length, i)
        break
      }
    }
    if (!raw) return undefined
  }
  const code = /[1-3]/.test(kind) ? `l${kind}` : `g${kind}`
  return { type: 'meaningMark', raw, code, tokens: this.lexer.inlineTokens(inner) }
}
