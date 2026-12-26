// @vitest-environment jsdom
import { describe, expect, it } from 'vitest'
import { phraseOfLine } from '../../lib/bridge/webstore-search'
import {
  buildSnippet,
  findInBlocks,
  foldText,
  foldWithMap,
  normalizeQuery,
  readMessageBlocks,
  rectOfRange,
} from './find-text'

function el(html: string): HTMLDivElement {
  const div = document.createElement('div')
  div.innerHTML = html
  return div
}

function textOf(at: StaticRange): string {
  const live = document.createRange()
  live.setStart(at.startContainer, at.startOffset)
  live.setEnd(at.endContainer, at.endOffset)
  return live.toString()
}

describe('find-text folding and position mapping', () => {
  it('folds Russian ё/Ё to е and ignores case', () => {
    const map = foldWithMap('Ёлка и ёжик, ЕЛЬ')
    expect(map.folded).toBe('елка и ежик, ель')
    expect(foldText('Ёлка и ёжик, ЕЛЬ')).toBe(map.folded)
    expect(normalizeQuery('  ЁжИк  ')).toBe('ежик')
  })

  it('keeps exact raw UTF-16 positions after Turkish İ whose lowercase expands in length', () => {
    const raw = 'İstanbul lift force'
    const map = foldWithMap(raw)
    // "İ".toLowerCase() is "i\u0307" (2 UTF-16 units for 1 raw unit).
    expect(map.folded).toBe('i\u0307stanbul lift force')
    expect(map.folded.length).toBe(raw.length + 1)

    const atLift = map.folded.indexOf('lift')
    expect(raw.slice(map.starts[atLift], map.ends[atLift + 3])).toBe('lift')

    const q = normalizeQuery('İstanbul')
    const atCity = map.folded.indexOf(q)
    expect(atCity).toBe(0)
    expect(raw.slice(map.starts[atCity], map.ends[atCity + q.length - 1])).toBe('İstanbul')
  })

  it('preserves UTF-16 surrogate pairs for emoji and maps following words cleanly', () => {
    const raw = '🚀 launch pad 😀 orbit'
    const map = foldWithMap(raw)
    expect(foldText(raw)).toBe(map.folded)

    const atLaunch = map.folded.indexOf('launch')
    expect(raw.slice(map.starts[atLaunch], map.ends[atLaunch + 5])).toBe('launch')

    const atEmoji = map.folded.indexOf('😀 orbit')
    expect(atEmoji).toBeGreaterThan(0)
    expect(raw.slice(map.starts[atEmoji], map.ends[atEmoji + '😀 orbit'.length - 1])).toBe('😀 orbit')
  })

  it('collapses any whitespace run to a single space while keeping exact spans', () => {
    const raw = '  hello \n\t  world  '
    const map = foldWithMap(raw)
    expect(map.folded).toBe('hello world')
    expect(raw.slice(map.starts[0], map.ends[map.folded.length - 1])).toBe('hello \n\t  world')
    expect(normalizeQuery('  hello\t\nworld ')).toBe('hello world')
  })

  it('requires at least two Unicode code points for a query', () => {
    expect(normalizeQuery('')).toBe('')
    expect(normalizeQuery('   ')).toBe('')
    expect(normalizeQuery('a')).toBe('')
    expect(normalizeQuery('🚀')).toBe('')
    expect(normalizeQuery('🚀!')).toBe('🚀!')
    expect(normalizeQuery('ab')).toBe('ab')
  })
})

describe('find-text DOM reading and matching', () => {
  it('matches a phrase spanning inline bold, links, code and meaning spans inside one block', () => {
    const root = el(
      `<div class="reply">
        <div class="rich">
          <p>The <strong>lifting <a href="https://example.com">force</a></strong> equals <code>rho * v</code> <span class="rt-own mk-word mk-link-1">squared</span>.</p>
        </div>
      </div>`,
    )
    const blocks = readMessageBlocks(root, 'm1', 1, false)
    expect(blocks).toHaveLength(1)
    const hits = findInBlocks(blocks, normalizeQuery('lifting force equals rho * v squared'))
    expect(hits).toHaveLength(1)
    expect(textOf(hits[0].range)).toBe('lifting force equals rho * v squared')
  })

  it('keeps no live ranges: the browser would update each of them at every change of the page', () => {
    const root = el('<div class="reply"><div class="rich"><p>lift and lift</p></div></div>')
    const hits = findInBlocks(readMessageBlocks(root, 'm1', 1, false), 'lift')
    expect(hits).toHaveLength(2)
    for (const hit of hits) expect(hit.range).not.toBeInstanceOf(Range)
  })

  it('measures nothing when the text of a match became shorter or left the page', () => {
    const root = el('<div class="reply"><div class="rich"><p>see lift</p></div></div>')
    document.body.append(root)
    // jsdom has no layout.
    const rect = {} as DOMRect
    Range.prototype.getBoundingClientRect = () => rect
    const [hit] = findInBlocks(readMessageBlocks(root, 'm1', 1, false), 'lift')
    expect(rectOfRange(hit.range)).toBe(rect)
    const node = hit.range.startContainer as Text
    node.data = 'see '
    expect(rectOfRange(hit.range)).toBeNull()
    node.data = 'see lift'
    expect(rectOfRange(hit.range)).toBe(rect)
    root.remove()
    expect(rectOfRange(hit.range)).toBeNull()
  })

  it('does not match across separate paragraphs, list items, table cells or code blocks', () => {
    const root = el(
      `<div class="reply"><div class="rich">
        <p>first para</p><p>second para</p>
        <ul><li>item one</li><li>item two</li></ul>
        <table><tbody><tr><td>cell alpha</td><td>cell beta</td></tr></tbody></table>
        <div class="code"><div class="code-head"><span class="code-lang">python</span><button>Copy code</button></div><pre><code>line one\nline two</code></pre></div>
      </div></div>`,
    )
    const blocks = readMessageBlocks(root, 'm2', 2, false)
    expect(findInBlocks(blocks, normalizeQuery('para second'))).toHaveLength(0)
    expect(findInBlocks(blocks, normalizeQuery('one item'))).toHaveLength(0)
    expect(findInBlocks(blocks, normalizeQuery('alpha cell'))).toHaveLength(0)
    // Inside one code block, newline collapses to space.
    const codeHits = findInBlocks(blocks, normalizeQuery('line one line two'))
    expect(codeHits).toHaveLength(1)
    expect(textOf(codeHits[0].range)).toBe('line one\nline two')
  })

  it('excludes buttons, code header, message actions, sr-only, drawings, SVG and KaTeX', () => {
    const root = el(
      `<div class="reply">
        <span class="sr-only">Offline tutor</span>
        <div class="rich">
          <p>Visible prose <span class="rt-own math-inline"><span class="katex"><span class="katex-mathml">formula word</span><span class="katex-html">formula word</span></span></span> after math.</p>
          <div class="code">
            <div class="code-head"><span class="code-lang">rust</span><button type="button">Copy code</button></div>
            <pre><code>fn lift() {}</code></pre>
          </div>
        </div>
        <figure data-testid="diagram-card"><svg><text>svg label</text></svg><figcaption>caption text</figcaption></figure>
        <div data-testid="message-actions"><button>Save to notes</button></div>
      </div>`,
    )
    const blocks = readMessageBlocks(root, 'm3', 1, false)
    expect(findInBlocks(blocks, normalizeQuery('offline'))).toHaveLength(0)
    expect(findInBlocks(blocks, normalizeQuery('formula word'))).toHaveLength(0)
    expect(findInBlocks(blocks, normalizeQuery('prose after'))).toHaveLength(0)
    expect(findInBlocks(blocks, normalizeQuery('rust'))).toHaveLength(0)
    expect(findInBlocks(blocks, normalizeQuery('copy code'))).toHaveLength(0)
    expect(findInBlocks(blocks, normalizeQuery('svg label'))).toHaveLength(0)
    expect(findInBlocks(blocks, normalizeQuery('caption text'))).toHaveLength(0)
    expect(findInBlocks(blocks, normalizeQuery('save to notes'))).toHaveLength(0)
    expect(findInBlocks(blocks, normalizeQuery('visible prose'))).toHaveLength(1)
    expect(findInBlocks(blocks, normalizeQuery('fn lift'))).toHaveLength(1)
  })

  it('returns non-overlapping matches in left-to-right order', () => {
    const root = el('<p>aaa aaaa ababa</p>')
    const blocks = readMessageBlocks(root, 'm4', 1, true)
    const aaHits = findInBlocks(blocks, normalizeQuery('aa'))
    // "aaa" -> 1 match (0..2), "aaaa" -> 2 matches (4..6, 6..8).
    expect(aaHits.map((h) => [h.rawStart, h.rawEnd])).toEqual([
      [0, 2],
      [4, 6],
      [6, 8],
    ])
    const abaHits = findInBlocks(blocks, normalizeQuery('aba'))
    expect(abaHits.map((h) => [h.rawStart, h.rawEnd])).toEqual([[9, 12]])
  })

  it('builds plain-text snippets with ellipsis when trimmed and never splits emoji', () => {
    const raw = 'Long opening sentence before the target word appears right here and continues with extra context afterwards.'
    const start = raw.indexOf('target')
    const end = start + 'target'.length
    const snip = buildSnippet(raw, start, end)
    expect(snip.before.startsWith('…')).toBe(true)
    expect(snip.match).toBe('target')
    expect(snip.after.startsWith(' word appears')).toBe(true)

    const atStart = buildSnippet('Target at the very start of the paragraph.', 0, 6)
    expect(atStart.before).toBe('')
    expect(atStart.match).toBe('Target')

    const withEmoji = 'a'.repeat(40) + ' 🚀🚀 target ' + 'b'.repeat(100) + '😀'
    const eStart = withEmoji.indexOf('target')
    const eSnip = buildSnippet(withEmoji, eStart, eStart + 6)
    expect(eSnip.match).toBe('target')
    expect(eSnip.before).not.toMatch(/[\uD800-\uDBFF](?![\uDC00-\uDFFF])|(?<![\uD800-\uDBFF])[\uDC00-\uDFFF]/)
    expect(eSnip.after).not.toMatch(/[\uD800-\uDBFF](?![\uDC00-\uDFFF])|(?<![\uD800-\uDBFF])[\uDC00-\uDFFF]/)
  })
})

describe('phraseOfLine (shared with webstore-search)', () => {
  it('strips Markdown prefixes, emphasis, links and inline code from a note line', () => {
    expect(phraseOfLine('## The **lift** `force` [explained](https://example.com)')).toBe('The lift force explained')
    expect(phraseOfLine('> - *First* point')).toBe('First point')
    expect(phraseOfLine('```python')).toBe('')
    expect(phraseOfLine('| --- | --- |')).toBe('')
  })
})
