// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import { closeOpen, patchBlocks, rememberDrawn, renderRichText } from './rich-text'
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

describe('patchBlocks', () => {
  it('keeps unchanged leading blocks and never leaves an old one behind', () => {
    const host = document.createElement('div')
    let shown: Node[] = []
    const show = (text: string) => (shown = patchBlocks(host, shown, renderRichText(text)))
    show('one\n\ntwo')
    const first = host.querySelector('p')
    show('one\n\ntwo and more\n\nthree')
    expect(host.querySelector('p')).toBe(first)
    // A block kept in the round before changes now: the node on the page goes.
    show('changed\n\ntwo and more')
    expect(Array.from(host.querySelectorAll('p')).map((p) => p.textContent)).toEqual(['changed', 'two and more'])
    show('')
    expect(host.childNodes).toHaveLength(0)
  })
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

describe('a block of code while the reply streams', () => {
  it('keeps its Copy button when pressed, and grows in place', () => {
    const host = document.createElement('div')
    let shown: Node[] = []
    const show = (text: string) => (shown = patchBlocks(host, shown, renderRichText(text, { streaming: true })))
    const F = '```'
    show(`${F}js\nlet a`)
    const copy = host.querySelector('button.copy') as HTMLButtonElement
    show(`${F}js\nlet a = 1`)
    expect(host.querySelector('button.copy')).toBe(copy)
    expect(host.querySelector('pre code')?.textContent).toContain('let a = 1')
    rememberDrawn(host, copy)
    copy.textContent = 'Copied'
    show(`${F}js\nlet a = 1\n${F}\n\nAnd so`)
    show(`${F}js\nlet a = 1\n${F}\n\nAnd so on`)
    expect(host.querySelector('button.copy')).toBe(copy)
    expect(copy.textContent).toBe('Copied')
    expect(host.querySelector('p')?.textContent).toBe('And so on')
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
