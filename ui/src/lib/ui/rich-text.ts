// Rich text pipeline for tutor replies: untrusted Markdown with LaTeX, sanitized, then filled
// with KaTeX formulas and app chrome (table scroll box, code header and Copy button). The marks of
// linked meaning (meaning.ts) become spans with class names chosen here, or plain words.
import DOMPurify from 'dompurify'
import katex from 'katex'
import { Marked, type RendererThis, type Tokens } from 'marked'
import { t } from '../i18n'
import { closeOpen, codeMask } from './close-open'
import { MARK_CLASSES, MAX_TEX, tokenizeMark } from './mark-token'
import { calm, colourTex, stripMarks, type Link } from './meaning'

/** Marks elements the renderer itself adds (wrappers, buttons, formula boxes). */
export const OWN_CLASS = 'rt-own'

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

/** True when KaTeX drew the formula. Only `\\htmlClass` with one of `classes` is trusted. */
function drawTex(el: HTMLElement, tex: string, display: boolean, classes?: ReadonlySet<string>): boolean {
  try {
    katex.render(tex, el, {
      displayMode: display,
      throwOnError: false,
      trust: classes ? (c) => c.command === '\\htmlClass' && classes.has(c.class) : false,
      strict: 'ignore',
      maxSize: 20,
      maxExpand: 200,
      output: 'htmlAndMathml',
      errorColor: 'currentColor',
    })
  } catch {
    return false
  }
  // KaTeX reports parse failures as .katex-error with a style attribute outside .katex.
  return !el.querySelector('.katex-error')
}

/** `prefix` is the per-call class prefix of a coloured reply; the model cannot know it. */
function fillFormula(el: HTMLElement, tex: string, display: boolean, doc: Document, prefix: string | null): void {
  el.removeAttribute('class')
  el.classList.add('rt-own', display ? 'math-display' : 'math-inline')
  const plain = colourTex(tex)
  const name = (link: Link) => `${prefix}l${link}`
  const coloured = prefix ? colourTex(tex, name) : plain
  if (coloured !== plain && drawTex(el, coloured, display, new Set([name(1), name(2), name(3)]))) {
    for (const link of [1, 2, 3] as const) {
      for (const part of el.querySelectorAll(`.${name(link)}`)) part.classList.replace(name(link), `mk-link-${link}`)
    }
    // The source kept beside the MathML is the formula, not our class names.
    const source = el.querySelector('annotation')
    if (source) source.textContent = plain
    return
  }
  // Colour that KaTeX refuses is dropped; a formula it cannot draw at all shows as code, which is
  // safe and readable.
  if (drawTex(el, plain, display)) return
  el.replaceChildren()
  const code = doc.createElement('code')
  code.textContent = plain
  el.appendChild(code)
}

// ---------------------------------------------------------------------------
// Formula boxes: empty when they leave the sanitizer, drawn when they enter the page.

interface Formula {
  /** As the model wrote it, marks of linked meaning included; never the per-call class prefix. */
  tex: string
  display: boolean
}

interface FormulaBox extends Formula {
  prefix: string | null
  done: boolean
}

const boxes = new WeakMap<Node, FormulaBox>()

/** Whether two formula boxes hold the same formula; undefined when neither node is one. */
export function sameFormula(a: Node, b: Node): boolean | undefined {
  const f = boxes.get(a)
  const g = boxes.get(b)
  if (!f && !g) return undefined
  return !!f && !!g && f.tex === g.tex && f.display === g.display && !!f.prefix === !!g.prefix
}

/** Draws the formulas in a sanitized node that are still empty: the slowest part of a reply. */
export function typeset(node: Node): void {
  if (!(node instanceof Element)) return
  for (const el of [node, ...node.querySelectorAll('span')]) {
    const box = boxes.get(el)
    if (!box || box.done) continue
    box.done = true
    fillFormula(el as HTMLElement, box.tex, box.display, document, box.prefix)
  }
}

// ---------------------------------------------------------------------------
// Public entry points.

/** More emphasis marks than this in one paragraph is not prose; the parser's time grows with their square. */
const MAX_MARKS = 1000

/** The source with such paragraphs fenced: they are shown as they were written, in one piece. */
function fenceFloods(source: string): string {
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

export interface RichTextOptions {
  streaming?: boolean
  /**
   * 'on' colours the marks of linked meaning that help; 'off' (the default) shows their words only,
   * as anything before an answer must.
   */
  links?: 'on' | 'off'
  /** `linksShown` of the whole answer, when `text` is only a part of it. */
  shown?: string
}

/** Safe links, the header of a code block and the scroll box of a table. */
function addChrome(frag: DocumentFragment, doc: Document): void {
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
}

/** A reply as pieces, one for each top-level Markdown token that shows something. */
export interface Pieces {
  /**
   * What each piece shows: equal keys mean equal nodes. A key holds HTML from before the sanitizer,
   * so it is only ever compared and never becomes part of the page.
   */
  readonly keys: readonly string[]
  /** The nodes of the pieces [from, to), out of the sanitizer; their formulas are still empty. */
  nodes(from: number, to: number): Node[][]
}

/** The whole reply, ready to be shown. */
export function renderRichText(text: string, opts: RichTextOptions = {}): DocumentFragment {
  const root = document.createDocumentFragment()
  const pieces = readRichText(text, opts)
  for (const node of pieces.nodes(0, pieces.keys.length).flat()) {
    typeset(node)
    root.append(node)
  }
  return root
}

/** The parser: formulas become placeholders, marks of linked meaning spans of the per-call class. */
function markdown(prefix: string, colour: boolean, placeholder: (tex: string, display: boolean) => string): Marked {
  const marked = new Marked({ gfm: true, breaks: false, async: false })
  marked.use({
    extensions: [
      ...(colour
        ? [
            {
              name: 'meaningMark',
              level: 'inline' as const,
              tokenizer: tokenizeMark,
              renderer(this: RendererThis, token: Tokens.Generic) {
                return `<span class="${prefix}${token.code}">${this.parser.parseInline(token.tokens!)}</span>`
              },
            },
          ]
        : []),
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
      text(token: Tokens.Text | Tokens.Escape) {
        // After an inline <code>, <kbd> or <pre> the parser takes text for finished HTML and would
        // pass on a broken tag that swallows the blocks after it. It is text here like any other.
        if ('escaped' in token) token.escaped = false
        return false
      },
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
  return marked
}

export function readRichText(text: string, opts: RichTextOptions = {}): Pieces {
  const doc = document
  const colour = opts.links === 'on'
  const worded = colour
    ? calm(text, { streaming: opts.streaming, shown: opts.shown })
    : stripMarks(text, { streaming: opts.streaming })
  const source = fenceFloods(opts.streaming ? closeOpen(worded) : worded)
  if (!source) return { keys: [], nodes: () => [] }

  const token = randomToken()
  const prefix = `rtm${token}-`
  const formulas: Formula[] = []
  const placeholder = (tex: string, display: boolean): string => {
    const index = formulas.length
    formulas.push({ tex, display })
    // Only the random per-call token and the index cross the sanitizer; the TeX never becomes
    // model-controlled HTML.
    return `<span class="${prefix}${index}"></span>`
  }

  const marked = markdown(prefix, colour, placeholder)
  const keys: string[] = []
  const parts: string[] = []
  const add = (html: string, first: number) => {
    if (!html) return
    // The prefix is new in every call: a formula is named by its source, a colour by its code.
    const named = html.replace(new RegExp(`${prefix}\\d*`, 'g'), '')
    keys.push(`${named}\n${JSON.stringify(formulas.slice(first))}`)
    parts.push(html)
  }
  try {
    // The whole text is read at once, so what a link definition, an open list or a tag does to
    // the blocks after it is already in their tokens.
    for (const token of marked.lexer(source)) {
      const first = formulas.length
      add(marked.parser([token]), first)
    }
  } catch {
    keys.length = parts.length = formulas.length = 0
    add(`<p>${escapeHtml(source)}</p>`, 0)
  }
  return { keys, nodes: (from, to) => sanitizePieces(parts.slice(from, to), { formulas, prefix, colour, doc }) }
}

interface ReadContext {
  formulas: readonly Formula[]
  prefix: string
  colour: boolean
  doc: Document
}

/** The nodes of each part: a function of that part alone, or equal keys would not mean equal nodes. */
function sanitizePieces(parts: readonly string[], context: ReadContext): Node[][] {
  if (!parts.length) return []
  // One pass for all parts. An empty element with the per-call name, which the model cannot know,
  // stands between two of them.
  const cut = `${context.prefix}cut`
  const pieces: Node[][] = [[]]
  for (const node of sanitizeHtml(parts.join(`<span class="${cut}"></span>`), context).childNodes) {
    if (node instanceof Element && node.classList.contains(cut)) pieces.push([])
    else pieces[pieces.length - 1].push(node)
  }
  if (pieces.length === parts.length) return pieces
  // An element of one part stayed open and took in what follows: each part by itself then.
  return parts.map((part) => [...sanitizeHtml(part, context).childNodes])
}

/**
 * The only way from a model's text into the page: everything a reply shows left DOMPurify here, as
 * nodes, and is never written out as HTML and read again.
 */
function sanitizeHtml(html: string, { formulas, prefix, colour, doc }: ReadContext): DocumentFragment {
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
    const code = cls.slice(prefix.length)
    if (colour && Object.hasOwn(MARK_CLASSES, code)) {
      span.className = `${OWN_CLASS} mk-word ${MARK_CLASSES[code]}`
      continue
    }
    const index = Number(code)
    if (Number.isInteger(index) && index >= 0 && index < formulas.length) {
      placeholders.push({ el: span, index })
    }
  }

  addChrome(frag, doc)

  // Remove any class that came from Markdown (only code language and task lists do); keep our
  // own wrappers and the formula placeholders.
  for (const el of Array.from(frag.querySelectorAll('[class]'))) {
    if (el.classList.contains(OWN_CLASS)) continue
    if (el.classList.length === 1 && el.classList[0].startsWith(prefix)) continue
    el.removeAttribute('class')
  }

  for (const { el, index } of placeholders) {
    boxes.set(el, { ...formulas[index], prefix: colour ? prefix : null, done: false })
  }
  return frag
}
