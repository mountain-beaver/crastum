import { describe, expect, it } from 'vitest'
import { asLink, calm, colourTex, linksShown, normalize, plotLinks, stripMarks } from './meaning'

/** A paragraph in which one link takes about half of the words, `extra` characters long beyond them. */
const crowded = (extra: number) => `${'[[1:eight ch]] '.repeat(8)}${'x'.repeat(extra)}`

describe('normalize', () => {
  it('keeps the three links, their formula form and the genders', () => {
    const text = '[[1:a]] [[2:b]] [[3:c]] $\\hl{1}{k}$ [[m:der Tisch]] [[f:die Frau]] [[n:das Buch]]'
    expect(normalize(text)).toBe(text)
  })

  it('shows numbers 4 to 9 and broken marks as their words', () => {
    expect(normalize('[[4:four]] [[9:nine]] $\\hl{4}{x}$ \\hl{a}{y}')).toBe('four nine $x$ y')
    expect(normalize('a [[1:]] b [[2:open\nc')).toBe('a  b open\nc')
    expect(normalize('[[1:one [[2:two]]')).toBe('one [[2:two]]')
    expect(normalize('$\\hl{1}x$ and $\\hl{2}{y$')).toBe('$x$ and $y$')
    expect(normalize('the end [[1:word]')).toBe('the end word')
  })

  it('leaves text that only looks like a mark', () => {
    const text = 'See [[Page]], [[1, 2], [3, 4]], [[0:x]], [[a:x]], [[1:a[0]]] and \\hline.'
    expect(normalize(text)).toBe(text)
  })

  it('leaves code alone, apart from the brackets of a whole gender mark in a code span', () => {
    const fenced = '```py\nx = a[[1:3]]\n[[m:der Tisch]] \\hl{1}{x}\n```'
    expect(normalize(fenced)).toBe(fenced)
    expect(normalize('`a[[1:2]]` `\\hl{1}{x}` `[[4:x]]` `[[m:der]`')).toBe('`a[[1:2]]` `\\hl{1}{x}` `[[4:x]]` `[[m:der]`')
    expect(normalize('`[[m:der Tisch]]`')).toBe('`der Tisch`')
    expect(stripMarks('``a ` [[1:x]]`` [[1:y]]')).toBe('``a ` [[1:x]]`` y')
  })

  it('knows code in a list, in a quote and by indentation', () => {
    for (const code of ['- item\n\n    ```r\n    a[[1:3]]\n    ```', '> ```r\n> a[[1:3]]\n> ```', 'Text\n\n    a[[1:3]]\n    b[[2:4]]', '~~~\na[[1:3]]\n~~~']) {
      expect(stripMarks(code), code).toBe(code)
    }
    expect(stripMarks('- item\n\n    more [[1:words]]')).toBe('- item\n\n    more words')
  })

  it('takes a lone backtick as a character, not as code', () => {
    expect(stripMarks('the ` key and [[1:x]]')).toBe('the ` key and x')
    expect(stripMarks('- a ` here\n- [[1:x]] and ` there')).toBe('- a ` here\n- x and ` there')
    expect(stripMarks('\\`[[1:x]]\\`')).toBe('\\`x\\`')
  })
})

describe('stripMarks', () => {
  it('keeps the words of every mark', () => {
    expect(stripMarks('The [[1:slope]] of [[m:der Berg]] and [[7:this]].')).toBe('The slope of der Berg and this.')
    expect(stripMarks('[[1:`total`]] and [[2:$x^2$]]')).toBe('`total` and $x^2$')
  })

  it('unwraps nested braces in \\hl and keeps the meaning of TeX', () => {
    expect(stripMarks('$y=\\hl{1}{k}x+\\hl{2}{\\frac{a_{1}}{b^{2}}}$')).toBe('$y=kx+\\frac{a_{1}}{b^{2}}$')
    expect(stripMarks('$\\hl{1}{\\hl{2}{a}+b}$')).toBe('$a+b$')
    expect(stripMarks('$x^\\hl{1}{10}$, $a_\\hl{2}{ij}$')).toBe('$x^{10}$, $a_{ij}$')
    expect(stripMarks('$\\frac\\hl{1}{a}{b}$')).toBe('$\\frac{a}{b}$')
    expect(stripMarks('$\\hl{1}{\\pi}r$')).toBe('${\\pi}r$')
    expect(stripMarks('$\\hl{1}{\\{a\\}}$')).toBe('$\\{a\\}$')
    expect(stripMarks('a \\\\hl{1}{x}')).toBe('a \\\\hl{1}{x}')
  })

  it('does not let a formula run across a blank line', () => {
    expect(stripMarks('\\hl{1}{a\n\nb}')).toBe('a\n\nb}')
  })
})

describe('calm: a colour without a partner says nothing', () => {
  it('drops a link used once in the whole answer', () => {
    expect(calm('[[1:slope]] and [[1:k]], one [[2:shift]]')).toBe('[[1:slope]] and [[1:k]], one shift')
  })

  it('counts words, formulas and plots alike', () => {
    expect(calm('[[1:slope]] $y=\\hl{1}{k}x$')).toBe('[[1:slope]] $y=\\hl{1}{k}x$')
    expect(linksShown('[[1:slope]] [[2:shift]]', [2, 3])).toBe('2')
    expect(linksShown('[[3:x]]', [3])).toBe('3')
    expect(calm('[[1:slope]]', { shown: linksShown('[[1:slope]]', [1]) })).toBe('[[1:slope]]')
  })

  it('counts over the whole answer when it shows one part', () => {
    const answer = 'The [[1:slope]].\n\nAnd [[1:k]].'
    expect(calm('The [[1:slope]].')).toBe('The slope.')
    expect(calm('The [[1:slope]].', { shown: linksShown(answer) })).toBe('The [[1:slope]].')
  })

  it('does not count a mark in code', () => {
    expect(calm('[[1:x]] `[[1:x]]`')).toBe('x `[[1:x]]`')
  })

  it('takes headings out of the count and of the colours', () => {
    expect(calm('# [[1:Slope]]\n\n[[1:slope]] and [[1:k]]')).toBe('# Slope\n\n[[1:slope]] and [[1:k]]')
    expect(calm('## [[1:Slope]] $\\hl{1}{k}$\n[[1:once]]')).toBe('## Slope $k$\nonce')
  })

  it('drops a phrase longer than 44 characters, unless it holds TeX', () => {
    const at = 'a'.repeat(44)
    expect(calm(`[[1:${at}]] [[1:b]]`)).toBe(`[[1:${at}]] [[1:b]]`)
    expect(calm(`[[1:${at}a]] [[1:b]] [[1:c]]`)).toBe(`${at}a [[1:b]] [[1:c]]`)
    const tex = `$${'x'.repeat(44)}$`
    expect(calm(`[[1:${tex}]] [[1:b]]`)).toBe(`[[1:${tex}]] [[1:b]]`)
  })

  it('drops all links of a paragraph longer than 160 characters with more than a quarter marked', () => {
    // 64 marked characters: more than a quarter of anything shorter than 256.
    expect(calm(crowded(100))).not.toContain('[[')
    expect(calm(crowded(200))).toContain('[[1:eight ch]]')
    expect(calm(crowded(10))).toContain('[[1:eight ch]]')
    // The other paragraphs keep theirs, and the dropped ones are not counted.
    expect(calm(`${crowded(100)}\n\n[[1:once]]`)).not.toContain('[[')
    expect(calm(`${crowded(100)}\n\n[[1:a]] [[1:b]]`).endsWith('\n\n[[1:a]] [[1:b]]')).toBe(true)
  })

  it('counts the paragraph without its syntax', () => {
    // 160 characters of words is not crowded, whatever the brackets add.
    const short = '[[1:eight ch]] '.repeat(8) + 'x'.repeat(88)
    expect(stripMarks(short)).toHaveLength(160)
    expect(calm(short)).toContain('[[1:')
    expect(calm(`${short}x`)).not.toContain('[[1:')
  })

  it('leaves a table crowded', () => {
    const table = `| ${crowded(100)} |\n| --- |`
    expect(calm(table)).toContain('[[1:eight ch]]')
  })

  it('drops every link in an answer about German and keeps the genders', () => {
    const text = '[[1:dem]] [[1:dem]] $\\hl{2}{x}$ $\\hl{2}{x}$\n\n[[m:dem Mann]]'
    expect(calm(text)).toBe('dem dem $x$ $x$\n\n[[m:dem Mann]]')
    expect(linksShown(text, [1, 1])).toBe('')
    expect(calm('`[[m:der]]` [[1:a]] [[1:a]]')).toBe('`der` [[1:a]] [[1:a]]')
  })

  it('keeps German table cells', () => {
    const table = '| Nom | Akk |\n| --- | --- |\n| [[m:der Tisch]] | [[m:den Tisch]] |\n| [[f:die Frau]] | [[n:das Buch]] |'
    expect(calm(table)).toBe(table)
  })
})

describe('a half-arrived mark at the end of a stream', () => {
  const full = 'A [[1:slope]] of $\\hl{1}{k}$, \\hl{2}{y} and [[m:der Tisch]] [[1:`k`]].'

  it('is hidden at every cut', () => {
    for (let i = 0; i <= full.length; i++) {
      const out = stripMarks(full.slice(0, i), { streaming: true })
      const outside = out.replace(/\$[^$]*\$?/g, '')
      expect(outside, `cut at ${i}: ${out}`).not.toMatch(/\[|\]|\\/)
    }
    expect(stripMarks(full, { streaming: true })).toBe('A slope of $k$, y and der Tisch `k`.')
  })

  it('keeps real brackets and code', () => {
    expect(stripMarks('see [[Page', { streaming: true })).toBe('see [[Page')
    expect(stripMarks('```r\na[[', { streaming: true })).toBe('```r\na[[')
  })

  it('stays when the text is complete', () => {
    expect(stripMarks('a list: [')).toBe('a list: [')
  })
})

describe('colourTex', () => {
  const name = (link: number) => `c${link}`

  it('turns link marks into \\htmlClass with the given names', () => {
    expect(colourTex('\\frac{\\hl{1}{U}}{[[2:R]]}', name)).toBe('\\frac{\\htmlClass{c1}{U}}{\\htmlClass{c2}{R}}')
    expect(colourTex('x^\\hl{3}{2}', name)).toBe('x^{\\htmlClass{c3}{2}}')
    expect(colourTex('\\hl{7}{a} [[m:der]]', name)).toBe('a der')
  })

  it('takes every mark out without names', () => {
    expect(colourTex('\\hl{1}{U}+\\hl{2}{R}')).toBe('U+R')
  })
})

describe('the links of plots', () => {
  it('takes only 1, 2 and 3', () => {
    expect([1, 2, 3, 0, 4, '1', null, 1.5].map(asLink)).toEqual([1, 2, 3, undefined, undefined, undefined, undefined, undefined])
    const block = (link: unknown) => ({ block: { kind: 'function_plot', link } })
    expect(plotLinks([block(2), block('3'), block(9), { block: { kind: 'svg' } }])).toEqual([2])
  })
})

describe('hostile sizes', () => {
  const run = (piece: string, length: number) => {
    const text = piece.repeat(Math.floor(length / piece.length))
    const start = performance.now()
    calm(text, { streaming: true })
    stripMarks(text)
    colourTex(text, (n) => `c${n}`)
    return performance.now() - start
  }
  // Four times the text takes about four times as long; a pass from every opener would take sixteen.
  it.each([
    '[[1:',
    '[[1:x]] ',
    '[[1:x]]\n\n',
    '[[1:a]',
    '\\hl{1}{',
    '\\hl{1}{a}',
    '\\hl{1}{x ',
    '\\hl ',
    '`[[m:a]]',
    '` `` ',
    '[[m:a]] ` ',
    '# [[1:a]]\n',
    '    [[1:a]]\n\n',
    '```\n[[1:\n',
    '- [[2:a]]\n',
    '> ',
    '[[',
  ])(
    'grows with the text for %j',
    (piece) => {
      run(piece, 10000)
      const short = Math.min(run(piece, 25000), run(piece, 25000))
      expect(run(piece, 100000)).toBeLessThan(short * 10 + 200)
    },
    30000,
  )

  it('grows with a long run of spaces or newlines', () => {
    for (const gap of [' ', '\n', '>', '\\']) {
      const start = performance.now()
      calm(`[[1:a]]${gap.repeat(100000)}\\hl{1}{b}`, { streaming: true })
      expect(performance.now() - start, JSON.stringify(gap)).toBeLessThan(500)
    }
  })
})
