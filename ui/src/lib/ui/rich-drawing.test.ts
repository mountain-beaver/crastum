// @vitest-environment jsdom
// The drawing of a growing reply: whatever the cuts, it ends as the whole text drawn at once.
import DOMPurify from 'dompurify'
import katex from 'katex'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { locale } from '../i18n'
import { linksShown } from './meaning'
import { RichDrawing } from './rich-drawing'
import { OWN_CLASS, renderRichText } from './rich-text'
import { REPLIES } from './rich-text.fixture'
import { MARKDOWN_VECTORS, dangers } from './xss.fixture'

const own = (el: Element) => el.classList.contains(OWN_CLASS)

function stage(links: 'on' | 'off' = 'on') {
  const host = document.createElement('div')
  document.body.append(host)
  const drawing = new RichDrawing(host)
  const show = (text: string, streaming = true) => drawing.show(text, { streaming, links, shown: links === 'on' ? linksShown(text) : '' })
  return { host, show }
}

/** The same numbers in every run. */
function random(seed: number): () => number {
  let a = seed
  return () => {
    a = (a + 0x6d2b79f5) | 0
    let x = Math.imul(a ^ (a >>> 15), 1 | a)
    x = (x + Math.imul(x ^ (x >>> 7), 61 | x)) ^ x
    return ((x ^ (x >>> 14)) >>> 0) / 4294967296
  }
}

/** Streams `text` in about `pieces` parts, looks at every state, then ends it. */
function stream(text: string, links: 'on' | 'off', seed: number, pieces: number, look: (host: Element) => void) {
  const { host, show } = stage(links)
  const next = random(seed)
  for (let at = 0; at < text.length; ) {
    at = Math.min(text.length, at + 1 + Math.floor((next() * 2 * text.length) / pieces))
    show(text.slice(0, at))
    look(host)
  }
  show(text, false)
  return host
}

function whole(text: string, links: 'on' | 'off'): Element {
  const host = document.createElement('div')
  host.append(renderRichText(text, { links, shown: links === 'on' ? linksShown(text) : '' }))
  return host
}

/** Two texts side by side read as one. */
function expectSame(host: Element, wanted: Element) {
  host.normalize()
  wanted.normalize()
  expect(host.innerHTML).toBe(wanted.innerHTML)
  expect(host.isEqualNode(wanted)).toBe(true)
}

afterEach(() => {
  document.body.innerHTML = ''
  vi.restoreAllMocks()
  locale.set('auto')
})

describe('a reply drawn while it arrives', () => {
  it.each(Object.keys(REPLIES))('%s: ends as the whole text drawn at once', (name) => {
    const text = REPLIES[name]
    for (const links of ['on', 'off'] as const) {
      const wanted = whole(text, links)
      for (const [seed, pieces] of [[1, 1], [2, 8], [3, 14], [4, 14]]) {
        expectSame(stream(text, links, seed, pieces, (host) => expect(dangers(host, own)).toEqual([])), wanted)
      }
    }
  })

  it.each(MARKDOWN_VECTORS)('lets nothing in at any cut: %j', (vector) => {
    const text = `before $x$\n\n${vector}\n\nafter [l](https://example.org)`
    const host = stream(text, 'on', 5, 25, (shown) => expect(dangers(shown, own)).toEqual([]))
    expect(dangers(host, own)).toEqual([])
    expectSame(host, whole(text, 'on'))
  })

  it.each(Object.keys(REPLIES))('%s: drawn again with and without colours it stays the same reply', (name) => {
    const text = REPLIES[name]
    const { host } = stage()
    const drawing = new RichDrawing(host)
    for (const links of ['on', 'off', 'on', 'off'] as const) {
      drawing.show(text, { streaming: false, links, shown: links === 'on' ? linksShown(text) : '' })
      expect(host.innerHTML).toBe(whole(text, links).innerHTML)
    }
  })

  it('shows a broken tag inside <code> as text and keeps it out of the blocks after it', () => {
    const { host, show } = stage()
    const start = 'Compare <code>x<div && y</code> now > 1.\n\n- one'
    for (const more of ['', '\n- one more', '\n- one more\n- two']) show(start + more)
    expect([...host.querySelectorAll('li')].map((li) => li.textContent?.trim())).toEqual(['one', 'one more', 'two'])
    expect(host.querySelector('p')?.textContent).toBe('Compare <code>x<div && y</code> now > 1.')
  })

  it('gives every piece its own nodes when the sanitizer returns them in one', () => {
    const wanted = whole('one $x$\n\ntwo\n\nthree', 'off').innerHTML
    // What an element left open does: the marks between the pieces end up inside it.
    vi.spyOn(DOMPurify, 'sanitize').mockImplementationOnce((() => {
      const swallowed = document.createDocumentFragment()
      swallowed.append(document.createElement('p'))
      return swallowed
    }) as unknown as typeof DOMPurify.sanitize)
    const { host, show } = stage('off')
    show('one $x$\n\ntwo\n\nthree', false)
    expect(host.innerHTML).toBe(wanted)
  })

  it('corrects an earlier paragraph when its link is defined at the end', () => {
    const { host, show } = stage()
    show('Read [the docs][d].\n\nMore words')
    expect(host.querySelector('a')).toBeNull()
    show('Read [the docs][d].\n\nMore words\n\n> [d]: https://example.org/', false)
    expect(host.querySelector('p a')?.getAttribute('href')).toBe('https://example.org/')
  })

  it('draws again in the words of another interface language', () => {
    const { host, show } = stage()
    show('```\na\n```', false)
    locale.set('de')
    show('```\na\n```', false)
    expect(host.querySelector('.copy')?.textContent).toBe('Code kopieren')
  })
})

describe('what is right already is left alone', () => {
  it('draws no formula twice, coloured or not, and none at the end', () => {
    const text = REPLIES.links3 + '\n\n- a $x$\n- b $\\hl{1}{k}+1$\n\n| t |\n|---|\n| $y$ |\n| $z$ |\n\nand $\\hl{2}{b}$ in the last line'
    // The colours are known from the start here: a colour that appears later does draw again.
    const shown = linksShown(text)
    const host = document.createElement('div')
    const drawing = new RichDrawing(host)
    const render = vi.spyOn(katex, 'render')
    for (let at = 1; at <= text.length; at += 3) drawing.show(text.slice(0, at), { streaming: true, links: 'on', shown })
    drawing.show(text, { streaming: true, links: 'on', shown })
    const formulas = host.querySelectorAll('.katex').length
    expect(host.querySelectorAll('.katex .mk-link-1').length).toBeGreaterThan(0)
    expect(render).toHaveBeenCalledTimes(formulas)
    const nodes = [...host.querySelectorAll('*')]
    drawing.show(text, { streaming: false, links: 'on', shown })
    expect(render).toHaveBeenCalledTimes(formulas)
    expect([...host.querySelectorAll('*')].every((el, i) => el === nodes[i])).toBe(true)
  })

  it.each([
    ['a paragraph', 'Some words $x^2$ and', ' more, then $y$ and the end'],
    ['a list', '- some item\n- second item\n- third', ' grows\n- fourth'],
    ['a table', '| a | b |\n|---|---|\n| some | two |', '\n| five | six |'],
    ['a block of code', '```\nsome line\nline two', '\nline three'],
  ])('keeps a selection in %s that still grows', (_, start, more) => {
    const { host, show } = stage()
    show(start)
    const walk = document.createTreeWalker(host, NodeFilter.SHOW_TEXT)
    while (walk.nextNode() && !(walk.currentNode as Text).data.toLowerCase().startsWith('some'));
    const range = document.createRange()
    range.setStart(walk.currentNode, 0)
    range.setEnd(walk.currentNode, 4)
    show(start + more)
    show(start + more, false)
    expect(range.toString().toLowerCase()).toBe('some')
    expect(host.contains(range.startContainer)).toBe(true)
  })

  it('keeps a pressed Copy button while its code grows and the reply goes on', () => {
    const { host, show } = stage()
    const F = '```'
    show(`${F}js\nlet a`)
    const copy = host.querySelector('button.copy') as HTMLButtonElement
    copy.textContent = 'Copied'
    show(`${F}js\nlet a = 1`)
    expect(host.querySelector('pre code')?.textContent).toContain('let a = 1')
    show(`${F}js\nlet a = 1\n${F}\n\nAnd so`)
    show(`${F}js\nlet a = 1\n${F}\n\nAnd so on`)
    expect(host.querySelector('button.copy')).toBe(copy)
    expect(copy.textContent).toBe('Copied')
    expect(host.querySelector('p')?.textContent).toBe('And so on')
  })

  it('keeps the blocks around a changed one and never leaves an old one behind', () => {
    const { host, show } = stage()
    const words = () => [...host.querySelectorAll('p')].map((p) => p.textContent)
    show('one\n\ntwo', false)
    const first = host.querySelector('p')
    show('one\n\ntwo and more\n\nthree', false)
    expect(host.querySelector('p')).toBe(first)
    const last = host.querySelector('p:last-of-type')
    show('one\n\n## head\n\nnew\n\nthree', false)
    expect(host.querySelector('p:last-of-type')).toBe(last)
    expect(host.textContent?.replace(/\s+/g, ' ')).toBe('one head new three ')
    show('changed\n\ntwo and more', false)
    expect(words()).toEqual(['changed', 'two and more'])
    show('', false)
    expect(host.childNodes).toHaveLength(0)
  })
})
