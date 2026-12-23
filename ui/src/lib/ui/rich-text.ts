// Rich text pipeline for tutor replies: untrusted Markdown with LaTeX, sanitized, then filled
// with KaTeX formulas and app chrome (table scroll box, code header and Copy button).
import DOMPurify from 'dompurify'
import katex from 'katex'
import { Marked, type RendererThis, type Tokens } from 'marked'
import { t } from '../i18n'

/** Marks elements the renderer itself adds (wrappers, buttons, formula boxes). */
export const OWN_CLASS = 'rt-own'

// ---------------------------------------------------------------------------
// Streaming: close or hold back an unfinished tail so half a construct never flashes.

interface Fence {
  char: string
  len: number
}

function fenceOpenAtEnd(s: string): Fence | null {
  let open: Fence | null = null
  for (const line of s.split('\n')) {
    if (!open) {
      const m = /^ {0,3}(`{3,}|~{3,})/.exec(line)
      if (m) open = { char: m[1][0], len: m[1].length }
    } else {
      const m = /^ {0,3}(`{3,}|~{3,})[ \t]*$/.exec(line)
      if (m && m[1][0] === open.char && m[1].length >= open.len) open = null
    }
  }
  return open
}

/**
 * 1 = character is outside fenced code and inline code spans, 0 = inside code (or an unclosed
 * backtick span on a line, which is treated as code while streaming math delimiters).
 */
function codeMask(s: string): Uint8Array {
  const mask = new Uint8Array(s.length).fill(1)
  let offset = 0
  let fence: Fence | null = null
  for (const line of s.split('\n')) {
    const start = offset
    const end = start + line.length
    offset = end + 1
    if (fence) {
      mask.fill(0, start, end)
      const m = /^ {0,3}(`{3,}|~{3,})[ \t]*$/.exec(line)
      if (m && m[1][0] === fence.char && m[1].length >= fence.len) fence = null
      continue
    }
    const m = /^ {0,3}(`{3,}|~{3,})/.exec(line)
    if (m) {
      fence = { char: m[1][0], len: m[1].length }
      mask.fill(0, start, end)
      continue
    }
    let i = 0
    while (i < line.length) {
      if (line[i] !== '`') {
        i++
        continue
      }
      let n = 1
      while (line[i + n] === '`') n++
      let j = i + n
      let closed = -1
      while (j < line.length) {
        if (line[j] === '`') {
          let m2 = 1
          while (line[j + m2] === '`') m2++
          if (m2 === n) {
            closed = j
            break
          }
          j += m2
          continue
        }
        j++
      }
      if (closed >= 0) {
        mask.fill(0, start + i, start + closed + n)
        i = closed + n
      } else {
        // Unclosed opener: hold the rest of the line back from math detection.
        mask.fill(0, start + i, end)
        break
      }
    }
  }
  return mask
}

function lastParagraphStart(s: string): number {
  const i = s.lastIndexOf('\n\n')
  return i < 0 ? 0 : i + 2
}

function cutUnclosedDoubleDollar(s: string): string {
  const mask = codeMask(s)
  let offset = 0
  let open: number | null = null
  for (const line of s.split('\n')) {
    const start = offset
    offset += line.length + 1
    let i = 0
    while (i < line.length) {
      const at = start + i
      if (!mask[at]) {
        i++
        continue
      }
      const ch = line[i]
      if (ch === '\\') {
        i += 2
        continue
      }
      if (ch === '$' && line[i + 1] === '$') {
        open = open === null ? at : null
        i += 2
        continue
      }
      i++
    }
  }
  if (open === null) return s
  // Hold back only a block opener or one in the trailing paragraph; earlier prose stays.
  const lineStart = s.lastIndexOf('\n', open - 1) + 1
  const before = s.slice(lineStart, open)
  const blockStart = /^\s*(?:>\s*)*(?:[-*+]\s+|\d+[.)]\s+)?$/.test(before)
  if (!blockStart && open < lastParagraphStart(s)) return s
  return s.slice(0, open).replace(/[ \t]+$/, '')
}

function cutUnclosedBackslashMath(s: string): string {
  const mask = codeMask(s)
  let parenOpen: number | null = null
  let bracketOpen: number | null = null
  let i = 0
  while (i < s.length) {
    if (!mask[i]) {
      i++
      continue
    }
    if (s[i] === '\\' && i + 1 < s.length && mask[i + 1]) {
      const next = s[i + 1]
      if (next === '(') parenOpen = i
      else if (next === ')' && parenOpen !== null) parenOpen = null
      else if (next === '[') bracketOpen = i
      else if (next === ']' && bracketOpen !== null) bracketOpen = null
      i += 2
      continue
    }
    i++
  }
  const lastLine = s.lastIndexOf('\n') + 1
  let cut: number | null = null
  if (parenOpen !== null && parenOpen >= lastLine) cut = parenOpen
  if (bracketOpen !== null) {
    const lineStart = s.lastIndexOf('\n', bracketOpen - 1) + 1
    const before = s.slice(lineStart, bracketOpen)
    const blockStart = /^\s*(?:>\s*)*(?:[-*+]\s+|\d+[.)]\s+)?$/.test(before)
    if (blockStart || bracketOpen >= lastParagraphStart(s)) {
      cut = cut === null ? bracketOpen : Math.min(cut, bracketOpen)
    }
  }
  if (cut === null) return s
  return s.slice(0, cut).replace(/[ \t]+$/, '')
}

function cutUnclosedInlineDollar(s: string): string {
  const lineStart = s.lastIndexOf('\n') + 1
  const mask = codeMask(s)
  let i = lineStart
  // Where the last search for a closing dollar ended, and whether it found one. A search from a
  // later opener before that place ends there too, so the line is read once.
  let endAt = -1
  let endClosed = false
  while (i < s.length) {
    if (!mask[i]) {
      i++
      continue
    }
    const ch = s[i]
    if (ch === '\\') {
      i += 2
      continue
    }
    if (ch !== '$') {
      i++
      continue
    }
    if (s[i + 1] === '$') {
      i += 2
      continue
    }
    const next = s[i + 1]
    if (next === undefined) {
      // A bare trailing dollar after a digit reads as currency ("costs 5$").
      if (i > lineStart && /\d/.test(s[i - 1])) {
        i++
        continue
      }
      return s.slice(0, i).replace(/[ \t]+$/, '')
    }
    if (/\s/.test(next)) {
      i++
      continue
    }
    const known = endAt > i + 1
    let j = known ? endAt : i + 1
    let closed: boolean = known && endClosed
    while (!known && j < s.length) {
      if (!mask[j]) {
        j++
        continue
      }
      const c = s[j]
      if (c === '\\') {
        j += 2
        continue
      }
      if (c === '$') {
        if (j === i + 1 || /\s/.test(s[j - 1])) {
          j++
          continue
        }
        const after = s[j + 1]
        if (after !== undefined && /\d/.test(after)) break
        closed = true
        break
      }
      j++
    }
    endAt = j
    endClosed = closed
    if (closed) {
      i = j + 1
      continue
    }
    // Money like "costs $5": keep the dollar, do not cut the tail.
    if (/\d/.test(next)) {
      i++
      continue
    }
    return s.slice(0, i).replace(/[ \t]+$/, '')
  }
  return s
}

function tidyTail(s: string): string {
  if (!s) return s
  const lineStart = s.lastIndexOf('\n') + 1
  let line = s.slice(lineStart)

  // Unclosed inline code span: drop its opening backticks so the delimiter does not flash.
  let openStart = -1
  let openLen = 0
  for (let i = 0; i < line.length; ) {
    if (line[i] !== '`') {
      i++
      continue
    }
    let n = 1
    while (line[i + n] === '`') n++
    if (openStart < 0) {
      openStart = i
      openLen = n
    } else if (n === openLen) {
      openStart = -1
      openLen = 0
    }
    i += n
  }
  if (openStart >= 0) line = (line.slice(0, openStart) + line.slice(openStart + openLen)).replace(/[ \t]+$/, '')

  // Half-written link at the end: show its text, not the syntax.
  const link = line.indexOf('](', line.lastIndexOf(')') + 1)
  if (link > 0) {
    const open = line.indexOf('[', line.lastIndexOf(']', link - 1) + 1)
    if (open >= 0 && open < link) line = line.slice(0, open) + line.slice(open + 1, link)
  }

  // Lone trailing emphasis delimiters.
  if (line.endsWith('**')) {
    const count = (line.match(/\*\*/g) ?? []).length
    if (count % 2 === 1) line = line.slice(0, -2).replace(/[ \t]+$/, '')
  } else if (line.endsWith('*')) {
    const singles = line.replace(/\*\*/g, '')
    if (((singles.match(/\*/g) ?? []).length % 2) === 1) line = line.slice(0, -1).replace(/[ \t]+$/, '')
  }

  s = s.slice(0, lineStart) + line

  // A trailing table separator row before any body rows would flash as its own paragraph.
  const nl = s.lastIndexOf('\n')
  if (nl > 0) {
    const last = s.slice(nl + 1)
    const prevStart = s.lastIndexOf('\n', nl - 1) + 1
    const prev = s.slice(prevStart, nl)
    if (
      prev.includes('|') &&
      last.includes('-') &&
      /^[ \t|:-]+$/.test(last)
    ) {
      s = s.slice(0, nl + 1)
    }
  }
  return s
}

/**
 * Makes the unfinished tail of a streaming reply displayable: closes an open code fence, holds
 * back an open formula, removes half-written links and dangling markers. Earlier paragraphs
 * are left as they are.
 */
export function closeOpen(text: string): string {
  let s = text.replace(/\r\n?/g, '\n')
  if (!s) return ''
  const fence = fenceOpenAtEnd(s)
  if (fence) {
    const closer = fence.char.repeat(Math.max(3, fence.len))
    return (s.endsWith('\n') ? s : s + '\n') + closer
  }
  s = cutUnclosedDoubleDollar(s)
  s = cutUnclosedBackslashMath(s)
  s = tidyTail(s)
  s = cutUnclosedInlineDollar(s)
  s = tidyTail(s)
  return s
}

// ---------------------------------------------------------------------------
// Markdown math extensions and rendering.

function findInlineMathStart(src: string): number | undefined {
  const dollar = src.indexOf('$')
  const paren = src.indexOf('\\(')
  const bracket = src.indexOf('\\[')
  let best = -1
  for (const at of [dollar, paren, bracket]) {
    if (at >= 0 && (best < 0 || at < best)) best = at
  }
  return best >= 0 ? best : undefined
}

/** Longest formula looked for: openers without an end must not each scan the whole reply. */
const MAX_TEX = 4000

function findUnescapedSeq(src: string, seq: string, from: number): number {
  let i = from
  const end = Math.min(src.length, from + MAX_TEX)
  while (i < end) {
    if (src.startsWith(seq, i)) return i
    if (src[i] === '\\') {
      i += 2
      continue
    }
    i++
  }
  return -1
}

function tokenizeInlineMath(src: string): Tokens.Generic | undefined {
  if (src[0] === '$') {
    if (src.startsWith('$$')) {
      const end = findUnescapedSeq(src, '$$', 2)
      if (end < 0 || end === 2) return undefined
      const tex = src.slice(2, end).trim()
      if (!tex) return undefined
      return { type: 'mathInline', raw: src.slice(0, end + 2), text: tex, display: true }
    }
    const next = src[1]
    if (next === undefined || next === '$' || /\s/.test(next)) return undefined
    let i = 2
    const end = Math.min(src.length, MAX_TEX)
    while (i < end) {
      const ch = src[i]
      if (ch === '\\') {
        i += 2
        continue
      }
      if (ch === '$') {
        if (i === 1 || /\s/.test(src[i - 1])) return undefined
        const after = src[i + 1]
        if (after !== undefined && /\d/.test(after)) return undefined
        const tex = src.slice(1, i)
        if (!tex) return undefined
        return { type: 'mathInline', raw: src.slice(0, i + 1), text: tex, display: false }
      }
      if (ch === '\n' && src[i + 1] === '\n') return undefined
      i++
    }
    return undefined
  }
  if (src.startsWith('\\(')) {
    const end = findUnescapedSeq(src, '\\)', 2)
    if (end < 0) return undefined
    const tex = src.slice(2, end).trim()
    if (!tex) return undefined
    return { type: 'mathInline', raw: src.slice(0, end + 2), text: tex, display: false }
  }
  if (src.startsWith('\\[')) {
    const end = findUnescapedSeq(src, '\\]', 2)
    if (end < 0) return undefined
    const tex = src.slice(2, end).trim()
    if (!tex) return undefined
    return { type: 'mathInline', raw: src.slice(0, end + 2), text: tex, display: true }
  }
  return undefined
}

function tokenizeBlockMath(src: string): Tokens.Generic | undefined {
  const dollars = /^ {0,3}\$\$([\s\S]{1,4000}?)\$\$[ \t]*(?=\n|$)/.exec(src)
  if (dollars) {
    const tex = dollars[1].trim()
    if (tex) return { type: 'mathBlock', raw: dollars[0], text: tex, display: true }
  }
  const brackets = /^ {0,3}\\\[([\s\S]{1,4000}?)\\\][ \t]*(?=\n|$)/.exec(src)
  if (brackets) {
    const tex = brackets[1].trim()
    if (tex) return { type: 'mathBlock', raw: brackets[0], text: tex, display: true }
  }
  return undefined
}

function escapeHtml(s: string): string {
  return s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;')
}

function randomToken(): string {
  const bytes = new Uint8Array(16)
  crypto.getRandomValues(bytes)
  let out = ''
  for (const b of bytes) out += b.toString(16).padStart(2, '0')
  return out
}

// ---------------------------------------------------------------------------
// Post-sanitize DOM adjustments.

function unwrap(el: Element): void {
  const parent = el.parentNode
  if (!parent) return
  while (el.firstChild) parent.insertBefore(el.firstChild, el)
  parent.removeChild(el)
}

function fillFormula(el: HTMLElement, tex: string, display: boolean, doc: Document): void {
  el.removeAttribute('class')
  el.classList.add('rt-own', display ? 'math-display' : 'math-inline')
  let failed = false
  try {
    katex.render(tex, el, {
      displayMode: display,
      throwOnError: false,
      trust: false,
      strict: 'ignore',
      maxSize: 20,
      maxExpand: 200,
      output: 'htmlAndMathml',
      errorColor: 'currentColor',
    })
  } catch {
    failed = true
  }
  // KaTeX reports parse failures as .katex-error with a style attribute outside .katex; show the
  // TeX source as code instead, which is safe and readable.
  if (!failed && el.querySelector('.katex-error')) failed = true
  if (failed) {
    el.replaceChildren()
    const code = doc.createElement('code')
    code.textContent = tex
    el.appendChild(code)
  }
}

// ---------------------------------------------------------------------------
// Public entry points.

/** Blocks the app changed after drawing them (a pressed Copy button), as they were drawn. */
const drawn = new WeakMap<Node, Node>()

/** Call before changing something inside a shown block, so the next drawing still recognises it. */
export function rememberDrawn(host: Element, inside: Node): void {
  let block: Node | null = inside
  while (block && block.parentNode !== host) block = block.parentNode
  if (block && !drawn.has(block)) drawn.set(block, block.cloneNode(true))
}

/** True when `old` shows `next` already, or does after its code grew in place. */
function sameBlock(old: Node, next: Node): boolean {
  if ((drawn.get(old) ?? old).isEqualNode(next)) return true
  if (!(old instanceof Element && next instanceof Element)) return false
  if (!old.classList.contains('code') || !next.classList.contains('code')) return false
  const code = old.querySelector('pre code')
  const grown = next.querySelector('pre code')
  if (!code || !grown || old.querySelector('.code-lang')?.textContent !== next.querySelector('.code-lang')?.textContent) return false
  code.textContent = grown.textContent
  if (drawn.has(old)) drawn.set(old, next.cloneNode(true))
  return true
}

/**
 * Shows `fragment` in `host`: the leading blocks that did not change stay the very same nodes, so a
 * selection, a table's scroll and focus on a Copy button survive. Returns the nodes shown now.
 */
export function patchBlocks(host: Element, shown: readonly Node[], fragment: DocumentFragment): Node[] {
  const next = Array.from(fragment.childNodes)
  let keep = 0
  while (keep < shown.length && keep < next.length && sameBlock(shown[keep], next[keep])) keep++
  for (const old of shown.slice(keep)) old.parentNode?.removeChild(old)
  const fresh = next.slice(keep)
  host.append(...fresh)
  return [...shown.slice(0, keep), ...fresh]
}

/** More emphasis marks than this in one paragraph is not prose; the parser's time grows with their square. */
const MAX_MARKS = 1000

/** The source with such paragraphs fenced: they are shown as they were written, in one piece. */
function calm(source: string): string {
  if ((source.match(/[*_~]+/g)?.length ?? 0) <= MAX_MARKS) return source
  const mask = codeMask(source)
  let offset = 0
  return source
    .split(/(\n[ \t]*\n)/)
    .map((part) => {
      const start = offset
      offset += part.length
      let marks = 0
      let longest = 3
      for (const m of part.matchAll(/([*_~])\1*/g)) {
        if (mask[start + m.index]) marks++
        if (m[1] === '~') longest = Math.max(longest, m[0].length + 1)
      }
      const fence = '~'.repeat(longest)
      return marks > MAX_MARKS ? `${fence}\n${part}\n${fence}` : part
    })
    .join('')
}

export function renderRichText(text: string, opts: { streaming?: boolean } = {}): DocumentFragment {
  const doc = document
  const source = calm(opts.streaming ? closeOpen(text) : text)
  const root = doc.createDocumentFragment()
  if (!source) return root

  const token = randomToken()
  const prefix = `rtm${token}-`
  const formulas: { tex: string; display: boolean }[] = []
  const placeholder = (tex: string, display: boolean): string => {
    const index = formulas.length
    formulas.push({ tex, display })
    // Only the random per-call token and the index cross the sanitizer; the TeX never becomes
    // model-controlled HTML.
    return `<span class="${prefix}${index}"></span>`
  }

  const marked = new Marked({ gfm: true, breaks: false, async: false })
  marked.use({
    extensions: [
      {
        name: 'mathInline',
        level: 'inline',
        start: findInlineMathStart,
        tokenizer: tokenizeInlineMath,
        renderer(this: RendererThis, token: Tokens.Generic) {
          return placeholder(token.text, Boolean(token.display))
        },
      },
      {
        name: 'mathBlock',
        level: 'block',
        tokenizer: tokenizeBlockMath,
        renderer(this: RendererThis, token: Tokens.Generic) {
          return placeholder(token.text, true)
        },
      },
    ],
    renderer: {
      html({ text }: Tokens.HTML | Tokens.Tag) {
        // Raw HTML from the model is meaning, not markup: show the tags as text.
        return escapeHtml(text)
      },
      image({ text }: Tokens.Image) {
        return escapeHtml(text)
      },
      heading(this: RendererThis, { tokens, depth }: Tokens.Heading) {
        const level = depth <= 2 ? 2 : depth === 3 ? 3 : 4
        return `<h${level}>${this.parser.parseInline(tokens)}</h${level}>\n`
      },
      checkbox({ checked }: Tokens.Checkbox) {
        // Escapes keep the source ASCII (the lint of the bundled mono font scans code points).
        return checked ? '\u2611 ' : '\u2610 '
      },
    },
  })

  let html = ''
  try {
    html = marked.parse(source, { async: false })
  } catch {
    html = `<p>${escapeHtml(source)}</p>`
  }

  const sanitized = DOMPurify.sanitize(html, {
    RETURN_DOM_FRAGMENT: true,
    ALLOWED_TAGS: [
      'p', 'br', 'hr', 'h2', 'h3', 'h4', 'ul', 'ol', 'li', 'blockquote', 'strong', 'em', 'del',
      'code', 'pre', 'table', 'thead', 'tbody', 'tr', 'th', 'td', 'a', 'span', 'div',
    ],
    ALLOWED_ATTR: ['href', 'title', 'start', 'align', 'colspan', 'rowspan', 'class'],
    ALLOW_DATA_ATTR: false,
    ALLOW_ARIA_ATTR: false,
    ALLOWED_URI_REGEXP: /^(?:https?:\/\/|mailto:)/i,
    // DOMPurify holds every other attribute to that pattern too; these are numbers and words.
    ADD_URI_SAFE_ATTR: ['start', 'align', 'colspan', 'rowspan'],
  })
  const frag = sanitized ?? doc.createDocumentFragment()

  // Collect our formula placeholders before stripping classes from model elements.
  const placeholders: { el: HTMLElement; index: number }[] = []
  for (const span of Array.from(frag.querySelectorAll('span'))) {
    if (span.classList.length !== 1) continue
    const cls = span.classList[0]
    if (!cls.startsWith(prefix)) continue
    const index = Number(cls.slice(prefix.length))
    if (Number.isInteger(index) && index >= 0 && index < formulas.length) {
      placeholders.push({ el: span, index })
    }
  }

  // Headings and links.
  for (const a of Array.from(frag.querySelectorAll('a'))) {
    const raw = a.getAttribute('href')
    const href = raw?.trim() ?? ''
    if (!href || !/^(?:https?:\/\/[^/\s]|mailto:)/i.test(href)) {
      unwrap(a)
      continue
    }
    if (href !== raw) a.setAttribute('href', href)
    // Where it goes, whatever its words say.
    a.setAttribute('title', href)
    a.setAttribute('target', '_blank')
    a.setAttribute('rel', 'noopener noreferrer nofollow')
  }

  // Code blocks: language label and Copy button in a wrapper.
  for (const pre of Array.from(frag.querySelectorAll('pre'))) {
    const code = pre.querySelector('code')
    let lang = ''
    if (code) {
      const cls = code.getAttribute('class') ?? ''
      const m = /^language-([A-Za-z0-9+#.-]{1,20})$/.exec(cls.trim())
      if (m) lang = m[1]
      code.removeAttribute('class')
    }
    pre.removeAttribute('class')
    const wrap = doc.createElement('div')
    wrap.className = 'code rt-own'
    const head = doc.createElement('div')
    head.className = 'code-head rt-own'
    const label = doc.createElement('span')
    label.className = 'code-lang rt-own'
    label.textContent = lang || t('lesson.rich.code')
    const copy = doc.createElement('button')
    copy.type = 'button'
    copy.className = 'copy rt-own'
    copy.textContent = t('lesson.rich.copyCode')
    head.append(label, copy)
    pre.parentNode?.insertBefore(wrap, pre)
    wrap.append(head, pre)
  }

  // Tables scroll inside their own focusable region.
  for (const table of Array.from(frag.querySelectorAll('table'))) {
    const wrap = doc.createElement('div')
    wrap.className = 'table-scroll rt-own'
    wrap.setAttribute('role', 'region')
    wrap.setAttribute('tabindex', '0')
    wrap.setAttribute('aria-label', t('lesson.rich.table'))
    table.parentNode?.insertBefore(wrap, table)
    wrap.appendChild(table)
  }

  // Remove any class that came from Markdown (only code language and task lists do); keep our
  // own wrappers and the formula placeholders.
  for (const el of Array.from(frag.querySelectorAll('[class]'))) {
    if (el.classList.contains(OWN_CLASS)) continue
    if (el.classList.length === 1 && el.classList[0].startsWith(prefix)) continue
    el.removeAttribute('class')
  }

  // Formulas: render KaTeX into the surviving placeholder nodes.
  for (const { el, index } of placeholders) {
    const { tex, display } = formulas[index]
    fillFormula(el, tex, display, doc)
  }

  root.appendChild(frag)
  return root
}
