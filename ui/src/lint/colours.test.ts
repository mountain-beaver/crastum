// A1: literal colours live only in lib/design/tokens.css. Components use var(--token).
import { describe, expect, it } from 'vitest'
import { TOKENS, declarations, markupOf, sourceFiles, styleOf } from './files'

const NAMED = [
  'white', 'black', 'red', 'green', 'blue', 'gray', 'grey', 'silver', 'orange', 'yellow', 'purple', 'navy',
  'teal', 'maroon', 'olive', 'lime', 'aqua', 'fuchsia', 'pink', 'brown', 'gold', 'indigo', 'violet', 'cyan',
  'magenta', 'crimson', 'coral', 'salmon', 'tomato', 'khaki', 'beige', 'ivory', 'lavender', 'tan', 'plum',
  'orchid', 'turquoise', 'chocolate', 'firebrick', 'darkgray', 'lightgray', 'dimgray', 'slategray', 'whitesmoke',
  'gainsboro', 'snow', 'linen', 'skyblue', 'steelblue', 'royalblue', 'dodgerblue', 'seagreen', 'limegreen',
]
const LITERAL = new RegExp(
  [
    String.raw`#[0-9a-fA-F]{3,8}\b`,
    String.raw`\b(?:rgba?|hsla?|hwb|lab|lch|oklab|oklch|color|color-mix|light-dark)\(`,
    String.raw`(?<![\w-])(?:${NAMED.join('|')})(?![\w-])`,
  ].join('|'),
  'i',
)

const files = sourceFiles(['.svelte', '.css']).filter((f) => f.path !== TOKENS)

describe('no literal colours outside the token file', () => {
  it('finds the component files', () => {
    expect(files.length).toBeGreaterThan(10)
  })

  for (const file of files) {
    it(file.rel, () => {
      const problems: string[] = []
      for (const d of declarations(styleOf(file))) {
        if (LITERAL.test(d.value)) problems.push(`${d.prop}: ${d.value}`)
      }
      if (file.rel.endsWith('.svelte')) {
        // Colour-bearing attributes in markup (SVG fill/stroke, inline style, color props).
        for (const m of markupOf(file.text).matchAll(/\s(fill|stroke|color|stop-color|style|background)=("[^"]*"|'[^']*')/g)) {
          if (LITERAL.test(m[2])) problems.push(`${m[1]}=${m[2]}`)
        }
      }
      expect(problems, `${file.rel} uses literal colours; add a token in lib/design/tokens.css`).toEqual([])
    })
  }

  it('the detector catches the usual forms', () => {
    for (const v of ['#fff', '#121314', 'rgb(0 0 0)', 'rgba(0,0,0,.5)', 'hsl(230 75% 76%)', 'oklch(70% .1 250)', 'white', '1px solid black'])
      expect(LITERAL.test(v), v).toBe(true)
    for (const v of ['var(--text)', 'transparent', 'currentColor', '1px solid var(--line)', 'inherit', 'var(--whitespace)'])
      expect(LITERAL.test(v), v).toBe(false)
  })
})
