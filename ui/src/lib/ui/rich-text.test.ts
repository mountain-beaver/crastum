// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import { closeOpen } from './close-open'
import { renderRichText } from './rich-text'
import { MARKDOWN_VECTORS, dangers } from './xss.fixture'

function hostFor(text: string, streaming = false): HTMLDivElement {
  const host = document.createElement('div')
  host.appendChild(renderRichText(text, { streaming }))
  document.body.appendChild(host)
  return host
}

function annotation(host: ParentNode): string | null {
  return host.querySelector('.katex annotation[encoding="application/x-tex"]')?.textContent ?? null
}

beforeEach(() => {
  delete (window as unknown as { pwned?: unknown }).pwned
})

afterEach(() => {
  document.body.innerHTML = ''
})

describe('renderRichText: Markdown structure', () => {
  it('shifts headings into the page outline', () => {
    const host = hostFor('# One\n\n## Two\n\n### Three\n\n#### Four\n\n##### Five')
    const tags = Array.from(host.querySelectorAll('h2, h3, h4')).map((el) => el.localName)
    expect(tags).toEqual(['h2', 'h2', 'h3', 'h4', 'h4'])
    expect(host.querySelectorAll('h1, h5, h6')).toHaveLength(0)
  })

  it('renders lists, quotes and emphasis with Cyrillic text', () => {
    const host = hostFor(
      '- первый\n- второй\n\n1. один\n2. два\n\n> цитата с **силой**\n\n**жирный** *курсив* ~~зачёркнутый~~',
    )
    expect(host.querySelectorAll('ul li')).toHaveLength(2)
    expect(host.querySelectorAll('ol li')).toHaveLength(2)
    expect(host.querySelector('blockquote')?.textContent).toContain('цитата с силой')
    expect(host.querySelector('blockquote strong')?.textContent).toBe('силой')
    expect(Array.from(host.querySelectorAll('strong')).map((el) => el.textContent)).toContain('жирный')
    expect(host.querySelector('em')?.textContent).toBe('курсив')
    expect(host.querySelector('del')?.textContent).toBe('зачёркнутый')
  })

  it('keeps the start of a list and the alignment of a column', () => {
    const host = hostFor('3. three\n4. four\n\n| a | b |\n|---|---:|\n| x | 1 |')
    expect(host.querySelector('ol')?.getAttribute('start')).toBe('3')
    expect(host.querySelector('td:last-child')?.getAttribute('align')).toBe('right')
  })

  it('wraps tables in a focusable scroll region', () => {
    const host = hostFor('| Имя | Значение |\n| --- | --- |\n| угол | 30° |')
    const wrap = host.querySelector('.table-scroll')
    expect(wrap).not.toBeNull()
    expect(wrap?.classList.contains('rt-own')).toBe(true)
    expect(wrap?.getAttribute('role')).toBe('region')
    expect(wrap?.getAttribute('tabindex')).toBe('0')
    expect(wrap?.getAttribute('aria-label')).toBe('Table')
    expect(wrap?.querySelector('table th')?.textContent).toBe('Имя')
    expect(wrap?.querySelector('table td')?.textContent).toBe('угол')
  })

  it('wraps code blocks with a language header and a Copy button', () => {
    const host = hostFor('```ts\nconst x = 1\n```\n\n```\nplain\n```')
    const blocks = Array.from(host.querySelectorAll('.code'))
    expect(blocks).toHaveLength(2)
    expect(blocks[0].classList.contains('rt-own')).toBe(true)
    expect(blocks[0].querySelector('.code-lang')?.textContent).toBe('ts')
    expect(blocks[0].querySelector('pre code')?.textContent?.trim()).toBe('const x = 1')
    expect(blocks[1].querySelector('.code-lang')?.textContent).toBe('Code')
    const copy = blocks[0].querySelector('button.copy')
    expect(copy?.classList.contains('rt-own')).toBe(true)
    expect(copy?.getAttribute('type')).toBe('button')
    expect(copy?.textContent).toBe('Copy code')
    expect(host.querySelector('code')?.getAttribute('class')).toBeNull()
  })

  it('escapes raw HTML instead of rendering it', () => {
    const host = hostFor('<b>bold</b> and <script>window.pwned=1</script>')
    expect(host.querySelector('b, script')).toBeNull()
    expect(host.textContent).toContain('<b>bold</b>')
    expect((window as unknown as { pwned?: unknown }).pwned).toBeUndefined()
  })
})

describe('renderRichText: formulas', () => {
  it('renders inline and block formulas with KaTeX', () => {
    const inline = hostFor('Inline $x^2 + y^2$ here')
    expect(inline.querySelector('.katex')).not.toBeNull()
    expect(annotation(inline)).toBe('x^2 + y^2')

    const block = hostFor('$$\n\\frac{a}{b}\n$$')
    expect(block.querySelector('.katex')).not.toBeNull()
    expect(annotation(block)).toBe('\\frac{a}{b}')
    expect(block.querySelector('.math-display')).not.toBeNull()

    const paren = hostFor('Inline \\(a+b\\) and display \\[c+d\\]')
    expect(annotation(paren)).toBe('a+b')
    expect(paren.querySelectorAll('.katex')).toHaveLength(2)
  })

  it('keeps money and escaped dollars as text', () => {
    const host = hostFor('It costs $5 and $10, and \\$3 more.')
    expect(host.querySelector('.katex')).toBeNull()
    expect(host.textContent).toContain('$5 and $10')
    expect(host.textContent).toContain('$3 more')
  })

  it('renders formulas in table cells and list items', () => {
    const host = hostFor('| a |\n| --- |\n| $\\alpha$ |\n\n- item $\\beta^2$\n\n$$\n\\gamma\n$$')
    expect(host.querySelector('td .katex')).not.toBeNull()
    expect(host.querySelector('li .katex')).not.toBeNull()
    expect(host.querySelectorAll('.katex').length).toBe(3)
  })

  it('renders inline $$..$$ in a sentence and block math inside a list item', () => {
    const host = hostFor('Before $$a^2$$ after')
    expect(host.querySelector('.katex')).not.toBeNull()
    expect(annotation(host)).toBe('a^2')
    expect(host.textContent).toContain('Before')

    const list = hostFor('- item\n  $$\n  b^2\n  $$')
    expect(list.querySelector('li .katex')).not.toBeNull()
    expect(annotation(list)).toBe('b^2')
  })

  it('shows task list checkboxes as symbols, not inputs', () => {
    const host = hostFor('- [x] done\n- [ ] todo')
    expect(host.querySelector('input')).toBeNull()
    expect(host.textContent).toContain('\u2611')
    expect(host.textContent).toContain('\u2610')
  })

  it('does not treat math inside code spans or fences as formulas', () => {
    const host = hostFor('`$x$` and\n\n```\n$$\ny\n$$\n```\n\n$$\nz\n$$')
    expect(host.querySelectorAll('.katex')).toHaveLength(1)
    expect(host.querySelector('pre code')?.textContent).toContain('$$\ny\n$$')
    expect(host.textContent).toContain('$x$')
  })

  it('does not throw on broken TeX and shows the source as code', () => {
    expect(() => hostFor('$\\frac{1}{$')).not.toThrow()
    expect(() => hostFor('$\\def\\a{\\a\\a}\\a$')).not.toThrow()
    const host = hostFor('$\\frac{1}{$')
    expect(host.querySelector('.katex-error')).toBeNull()
    expect(host.querySelector('code')?.textContent).toBe('\\frac{1}{')
  })
})

describe('closeOpen and streaming', () => {
  it('closes an open code fence', () => {
    const closed = closeOpen('```js\nconst a = 1')
    expect(closed).toContain('const a = 1\n```')
    const host = hostFor('```js\nconst a = 1', true)
    expect(host.querySelector('pre code')?.textContent).toContain('const a = 1')
  })

  it('holds back an open $$ block and an unclosed inline formula', () => {
    expect(closeOpen('before\n$$\n\\frac{1}{2}')).not.toContain('frac')
    const display = hostFor('before\n$$\n\\frac{1}{2}', true)
    expect(display.querySelector('.katex')).toBeNull()
    expect(display.textContent).toContain('before')

    expect(closeOpen('value $x^2')).toBe('value')
    expect(closeOpen('costs $5')).toBe('costs $5')
    const inline = hostFor('value $x^2', true)
    expect(inline.querySelector('.katex')).toBeNull()
  })

  it('does not touch earlier paragraphs', () => {
    expect(closeOpen('open $x stays\n\nlast $y')).toBe('open $x stays\n\nlast')
  })

  it('shows the text of a half-written link and hides trailing markers', () => {
    expect(closeOpen('[docs](htt')).toBe('docs')
    expect(closeOpen('bold **')).toBe('bold')
    expect(closeOpen('em *')).toBe('em')
    expect(closeOpen('code `')).toBe('code')
    expect(closeOpen('| a | b |\n| --- | --- |')).not.toContain('---')
    expect(hostFor('[docs](htt', true).querySelector('a')).toBeNull()
    expect(hostFor('[docs](htt', true).textContent).toContain('docs')
  })

  it('renders every prefix of a rich reply in streaming mode without a formula error', () => {
    const sample = [
      '## Ответ',
      '',
      'Текст с **жирным**, *курсивом*, `$code$` и [ссылкой](https://example.com).',
      '',
      '- пункт с формулой $a^2 + b^2 = c^2$',
      '- второй пункт',
      '',
      '| Имя | Значение |',
      '| --- | --- |',
      '| альфа | $\\frac{1}{2}$ |',
      '',
      '> цитата',
      '',
      '```ts',
      'const x = "$not math$";',
      '```',
      '',
      '$$',
      '\\int_0^1 x^2 \\, dx = \\frac{1}{3}',
      '$$',
      '',
      'Цена $5 и \\$3, [конец](https://example.com/end)',
    ].join('\n')
    for (let i = 0; i <= sample.length; i++) {
      const host = hostFor(sample.slice(0, i), true)
      expect(host.querySelector('.katex-error'), `prefix ${i}: ${JSON.stringify(sample.slice(0, i))}`).toBeNull()
    }
  }, 30000)
})

describe('renderRichText: hostile sizes', () => {
  const time = (piece: string, length: number) => {
    const start = performance.now()
    renderRichText(piece.repeat(Math.floor(length / piece.length)), { streaming: true })
    return performance.now() - start
  }
  // Growth, not milliseconds: a busy computer slows both sizes. Four times the text takes about
  // four times as long; a scan of the whole reply from every opener would take sixteen.
  // "$a" and "$$a " close each other: KaTeX draws thousands of formulas there.
  it.each(['\\(a ', '$a ', '$a', '$$a ', '\\[a ', '`a ', '[a](', '**a ', '| a '])(
    'does not hang on many openers of %j',
    (piece) => {
      time(piece, 2000)
      const short = Math.min(time(piece, 10000), time(piece, 10000))
      expect(time(piece, 40000)).toBeLessThan(short * 10 + 200)
    },
    30000,
  )
})

describe('renderRichText: XSS boundary', () => {
  for (const vector of MARKDOWN_VECTORS) {
    for (const streaming of [false, true]) {
      it(`is safe for ${JSON.stringify(vector.slice(0, 36))} (streaming ${streaming})`, () => {
        const host = hostFor(vector, streaming)
        expect(dangers(host, (el) => el.classList.contains('rt-own'))).toEqual([])
        expect((window as unknown as { pwned?: unknown }).pwned).toBeUndefined()
      })
    }
  }

  it('keeps https and mailto links, and turns other links into text', () => {
    const host = hostFor(
      '[ok](https://ok.example/a?b=1#c) [mail](mailto:a@b.example) [bad](javascript:alert(1)) [rel](/x)',
    )
    const links = Array.from(host.querySelectorAll('a'))
    expect(links).toHaveLength(2)
    expect(links[0].getAttribute('href')).toBe('https://ok.example/a?b=1#c')
    expect(links[0].getAttribute('target')).toBe('_blank')
    expect(links[0].getAttribute('rel')).toBe('noopener noreferrer nofollow')
    expect(links[1].getAttribute('href')).toBe('mailto:a@b.example')
    expect(host.textContent).toContain('bad')
    expect(host.querySelectorAll('a[href="javascript:alert(1)"]')).toHaveLength(0)
  })
})

describe('renderRichText: edge cases', () => {
  it('handles empty text', () => {
    const host = hostFor('')
    expect(host.childNodes).toHaveLength(0)
    expect(host.textContent).toBe('')
  })

  it('handles CRLF input', () => {
    const host = hostFor('# Title\r\n\r\n- one\r\n- two\r\n\r\n| a |\r\n| --- |\r\n| b |\r\n')
    expect(host.querySelector('h2')?.textContent).toBe('Title')
    expect(host.querySelectorAll('li')).toHaveLength(2)
    expect(host.querySelector('td')?.textContent).toBe('b')
  })

  it('handles a reply that is only a formula', () => {
    expect(hostFor('$x$').querySelector('.katex')).not.toBeNull()
    expect(hostFor('$$\ny = 1\n$$').querySelector('.katex')).not.toBeNull()
  })

  it('keeps emoji text', () => {
    const host = hostFor('Привет 👋🏽 **мир** 🌍')
    expect(host.textContent).toContain('👋🏽')
    expect(host.textContent).toContain('🌍')
    expect(host.querySelector('strong')?.textContent).toBe('мир')
  })

  it('renders 64 KiB of text', () => {
    const big = 'lorem ipsum dolor sit amet '.repeat(3000)
    expect(big.length).toBeGreaterThan(65536)
    const start = performance.now()
    const host = hostFor(big)
    const elapsed = performance.now() - start
    expect(host.textContent?.length).toBeGreaterThan(60000)
    expect(elapsed).toBeLessThan(2000)
  })
})

describe('hostile length', () => {
  const N = 64 * 1024
  const fill = (s: string) => s.repeat(Math.ceil(N / s.length)).slice(0, N)
  const cases: [string, string][] = [
    ['openers without a closing dollar', fill('$1 ')],
    ['dollars before digits', fill('$a ') + 'x$1'],
    ['open brackets', fill('[')],
    ['brackets and a closed link', fill('[') + '](x) '],
    ['a table line that is none', 'a|b\n' + fill('-') + 'x'],
    ['emphasis marks', fill('*a_')],
  ]
  for (const [name, text] of cases) {
    it(`${name}: closing the tail is linear`, () => {
      const from = performance.now()
      closeOpen(text)
      expect(performance.now() - from).toBeLessThan(500)
    })
  }

  it('emphasis marks beyond any prose are shown as written, code is left alone', () => {
    const from = performance.now()
    const host = hostFor(`${fill('*a_')}\n\n*one* \`x_y\``)
    expect(performance.now() - from).toBeLessThan(1500)
    expect(host.querySelector('pre code')?.textContent?.startsWith('*a_*a_')).toBe(true)
    expect(host.querySelector('em')?.textContent).toBe('one')
    expect(host.querySelector('p code')?.textContent).toBe('x_y')
  })
})

describe('renderRichText: links of meaning', () => {
  function coloured(text: string, streaming = false, shown?: string): HTMLDivElement {
    const host = document.createElement('div')
    host.appendChild(renderRichText(text, { streaming, links: 'on', shown }))
    document.body.appendChild(host)
    return host
  }
  const texts = (host: ParentNode, selector: string) => Array.from(host.querySelectorAll(selector)).map((el) => el.textContent)

  const ohm = 'The [[1:voltage]] over the [[2:resistance]]:\n\n$$I=\\frac{\\hl{1}{U}}{\\hl{2}{R}}$$'

  it('colours the words and the symbols of a formula alike', () => {
    const host = coloured(ohm)
    expect(texts(host, '.mk-word.mk-link-1')).toEqual(['voltage'])
    expect(texts(host, '.katex .mk-link-1')).toEqual(['U'])
    expect(texts(host, '.katex .mk-link-2')).toEqual(['R'])
    expect(host.textContent).not.toContain('[[')
    expect(annotation(host)).toBe('I=\\frac{U}{R}')
    expect(host.innerHTML).not.toMatch(/rtm|htmlClass/)
  })

  it('announces nothing extra: the text reads the same as without colours', () => {
    const plain = hostFor(ohm)
    const host = coloured(ohm)
    expect(host.querySelector('p')!.textContent).toBe(plain.querySelector('p')!.textContent)
    expect(host.querySelectorAll('[aria-label], [title], [role]')).toHaveLength(0)
  })

  it('strips all marks when links are off, which is the default', () => {
    const text = `${ohm}\n\n[[m:der Tisch]] [[4:x]] \\hl{1}{y}`
    for (const host of [hostFor(text), hostFor(text, true)]) {
      expect(host.querySelector('[class*="mk-"]')).toBeNull()
      expect(host.textContent).toContain('der Tisch x y')
      expect(host.textContent).not.toMatch(/\[\[|\\hl/)
      expect(annotation(host)).toBe('I=\\frac{U}{R}')
    }
  })

  it('colours genders in table cells and in formatted words', () => {
    const host = coloured('| Nom | Dat |\n| --- | --- |\n| [[m:der Tisch]] | [[f:der **Frau**]] |\n\n[[n:das Buch]]')
    expect(texts(host, 'td .mk-gender-m')).toEqual(['der Tisch'])
    expect(texts(host, 'td .mk-gender-f strong')).toEqual(['Frau'])
    expect(texts(host, 'p .mk-gender-n')).toEqual(['das Buch'])
  })

  it('colours \\hl written outside a formula, and a mark around code', () => {
    const host = coloured('\\hl{1}{sum of {all}} and [[1:`total`]]')
    expect(texts(host, '.mk-link-1')).toEqual(['sum of {all}', 'total'])
    expect(host.querySelector('.mk-link-1 code')?.textContent).toBe('total')
  })

  it('never colours code', () => {
    const host = coloured('[[1:a]] [[1:b]] `x[[1:2]] \\hl{1}{z}`\n\n```py\ny[[1:3]] = [[m:der]]\n```')
    expect(host.querySelectorAll('code [class*="mk-"]')).toHaveLength(0)
    expect(host.querySelector('p code')?.textContent).toBe('x[[1:2]] \\hl{1}{z}')
    expect(host.querySelector('pre code')?.textContent).toContain('y[[1:3]] = [[m:der]]')
  })

  it('counts partners over the whole answer when told', () => {
    expect(coloured('[[1:once]]').querySelector('.mk')).toBeNull()
    expect(coloured('[[1:once]]', false, '1').querySelector('.mk-link-1')).not.toBeNull()
    expect(coloured('[[1:a]] [[1:b]]', false, '').querySelector('[class*="mk-"]')).toBeNull()
  })

  it('shows no brackets at any cut of a streaming reply', () => {
    const full = 'A [[1:slope]] of [[1:`k`]]: $y=\\hl{1}{k}x$ and \\hl{1}{k}, [[m:der Tisch]].'
    for (const links of ['on', 'off'] as const) {
      for (let i = 0; i <= full.length; i++) {
        const host = document.createElement('div')
        host.appendChild(renderRichText(full.slice(0, i), { streaming: true, links, shown: '1' }))
        expect(host.textContent, `${links}, cut at ${i}`).not.toMatch(/\[|\]|\\hl|\*/)
      }
    }
  })

  it.each([
    '[[1:<img src=x onerror="window.pwned=1">]] [[1:b]]',
    '[[m:"><script>window.pwned=1</script>]]',
    '[[1:" onmouseover="window.pwned=1]] [[1:b]]',
    '[[1:$]] [[1:$]]',
    '[[1:\\]] [[1:x]]',
    '[[1:x]]]] [[1:y]]',
    '[[1:x](javascript:window.pwned=1)]] [[1:y]]',
    '[[1:[x](javascript:window.pwned=1)]]',
    '[[1:a|b]] [[1:c]]\n\n| [[1:a|b]] |\n| - |',
    '$\\hl{1}{\\href{javascript:window.pwned=1}{x}}$ $\\hl{1}{y}$',
    '$\\hl{1}{\\url{https://evil.example}}$ $\\hl{1}{y}$',
    '$\\hl{1}{\\htmlClass{shell}{x}}$ $\\hl{1}{y}$',
    '$\\hl{1}{\\includegraphics{https://evil.example/x.png}}$ $\\hl{1}{y}$',
    '$\\htmlClass{mk-link-1}{x} \\htmlId{app}{y} \\htmlStyle{color:red}{z} \\htmlData{a=b}{w} \\hl{1}{v}$ $\\hl{1}{v}$',
    '$\\def\\htmlClass#1#2{\\htmlId{#1}{#2}} \\hl{1}{x}$ $\\hl{1}{y}$',
    '\\hl{1}{<b onclick=window.pwned=1>x</b>} [[1:y]]',
  ])('keeps %j from reaching a tag, an attribute or a class', (text) => {
    const host = coloured(text)
    expect(dangers(host, (el) => el.classList.contains('rt-own'))).toEqual([])
    expect(host.querySelector('a, img, script, b')).toBeNull()
    expect(host.querySelector('.shell, [id], [data-a]')).toBeNull()
    expect(host.innerHTML).not.toMatch(/rtm[0-9a-f]{8}-[lg]/)
    expect((window as unknown as { pwned?: unknown }).pwned).toBeUndefined()
  })

  it('refuses \\htmlClass typed by the model, also with our class names', () => {
    const host = coloured('$\\htmlClass{mk-link-1}{x}$ $\\hl{2}{a} + \\htmlClass{mk-link-3}{y}$ $\\hl{2}{b}$')
    expect(host.querySelector('.mk-link-1, .mk-link-3')).toBeNull()
    expect(texts(host, '.katex .mk-link-2')).toEqual(['a', 'b'])
  })

  it('draws the formula without colour when KaTeX cannot take the mark', () => {
    const host = coloured('$$\\begin{aligned}\\hl{1}{a &= b}\\end{aligned}$$\n\n$\\hl{1}{c}$')
    expect(host.querySelectorAll('.katex')).toHaveLength(2)
    expect(host.querySelector('.math-display code')).toBeNull()
    expect(host.querySelector('.math-display .mk-link-1')).toBeNull()
  })

  it.each(['[[1:', '[[1:x]] ', '[[m:a]]\n\n', '\\hl{1}{', '\\hl{1}{a} ', '$\\hl{1}{a}$ '])(
    'does not hang on 100 kB of %j',
    (piece) => {
      const time = (length: number) => {
        const start = performance.now()
        renderRichText(piece.repeat(Math.floor(length / piece.length)), { streaming: true, links: 'on' })
        return performance.now() - start
      }
      time(2000)
      const short = Math.min(time(25000), time(25000))
      expect(time(100000)).toBeLessThan(short * 10 + 200)
    },
    120000,
  )
})
