// Links of meaning (D-117): the marks a tutor writes so that the words, the formula and the graph
// of one thing share a colour, and German nouns show their gender.
//   [[1:words]] [[2:..]] [[3:..]]   a link in text
//   \hl{1}{k}                       a link inside a formula
//   [[m:der Tisch]] [[f:..]] [[n:..]] the gender of a German noun
// Anything else (numbers 4 to 9, a broken mark) is shown as its plain words. The text is untrusted
// model output: nothing here builds HTML. Pure, no DOM; the work grows with the size of the text.

export type Link = 1 | 2 | 3
export type MarkKind = Link | 'm' | 'f' | 'n'

/** The link a value names, or undefined for anything that is not one. */
export function asLink(value: unknown): Link | undefined {
  return value === 1 || value === 2 || value === 3 ? value : undefined
}

/** The links the plots of an answer are drawn with: they are partners of the marked words. */
export function plotLinks(visuals: readonly { block: { kind: string } }[]): Link[] {
  return visuals.flatMap(({ block }) => {
    const link = block.kind === 'function_plot' && 'link' in block ? asLink(block.link) : undefined
    return link ? [link] : []
  })
}

/** One mark: its opening syntax is [from, body), its words [body, end), its closing syntax [end, to). */
interface Mark {
  from: number
  body: number
  end: number
  to: number
  /** Null: only the words are shown. */
  kind: MarkKind | null
  /** Written as \hl{..}{..}. */
  formula: boolean
}

/** Text without any of this has no marks and is returned as it came. */
const MAY_MARK = /\[\[|\\hl/
const OPENER = /\[\[([1-9mfn]):|\\hl[ \t]*\{([^{}[\]\n]{0,20})\}[ \t]*/g
const NEXT_OPENER = /\[\[[1-9mfn]:/y
/** The start of a mark at the very end of a text that is still arriving. */
const HALF_TAIL = /(?:\[\[[1-9mfn]|\[\[?|\\(?:h(?:l(?:[ \t]*\{[^{}\n]{0,20})?)?)?)$/

/** Rules of a calm answer. */
const LONG_PHRASE = 44
const SHORT_PARAGRAPH = 160
const CROWDED = 0.25
/** \hl inside \hl beyond this depth is not a meaning, only work for the parsers. */
const MAX_NESTING = 4

const isLink = (kind: MarkKind | null): kind is Link => typeof kind === 'number'
const isGender = (kind: MarkKind | null): boolean => typeof kind === 'string'

function kindOf(written: string): MarkKind | null {
  if (written === 'm' || written === 'f' || written === 'n') return written
  return asLink(Number(written)) ?? null
}

// ---------------------------------------------------------------------------
// Code is left alone.

const PROSE = 0
const INLINE_CODE = 1
const BLOCK_CODE = 2

const FENCE_OPEN = /^[ \t]*(?:>[ \t]*)*(?:(?:[-*+]|\d{1,9}[.)])[ \t]+)?(`{3,}|~{3,})(.*)$/
const FENCE_CLOSE = /^[ \t]*(?:>[ \t]*)*(`{3,}|~{3,})[ \t]*$/
const LIST_LINE = /^[ \t]*(?:[-*+]|\d{1,9}[.)])[ \t]/
/** A line that starts a block of its own: an inline code span does not run across it. */
const BLOCK_LINE = /^[ \t]*(?:#{1,6}[ \t]|[-*+][ \t]|\d{1,9}[.)][ \t]|\||>)/

function escaped(s: string, at: number): boolean {
  let n = 0
  while (s[at - 1 - n] === '\\') n++
  return n % 2 === 1
}

/** Marks the inline code spans of one block: a run of backticks closes at the next run of its length. */
function maskSpans(s: string, start: number, end: number, mask: Uint8Array): void {
  const runs: { at: number; length: number }[] = []
  for (const m of s.slice(start, end).matchAll(/`+/g)) {
    const skip = escaped(s, start + m.index) ? 1 : 0
    if (m[0].length > skip) runs.push({ at: start + m.index + skip, length: m[0].length - skip })
  }
  const same = new Map<number, { list: number[]; next: number }>()
  runs.forEach((run, i) => {
    const entry = same.get(run.length)
    if (entry) entry.list.push(i)
    else same.set(run.length, { list: [i], next: 0 })
  })
  for (let i = 0; i < runs.length; i++) {
    const entry = same.get(runs[i].length)!
    while (entry.next < entry.list.length && entry.list[entry.next] <= i) entry.next++
    const close = entry.list[entry.next]
    if (close === undefined) continue
    mask.fill(INLINE_CODE, runs[i].at, runs[close].at + runs[close].length)
    i = close
  }
}

/** For every character: prose, inline code, or a code block (fenced or indented). */
function codeMask(s: string): Uint8Array {
  const mask = new Uint8Array(s.length)
  let offset = 0
  let block = 0
  let fence: string | null = null
  let blankBefore = true
  let indented = false
  let inList = false
  for (const line of s.split('\n')) {
    const start = offset
    const end = start + line.length
    offset = end + 1
    if (fence) {
      mask.fill(BLOCK_CODE, start, end + 1)
      const close = FENCE_CLOSE.exec(line)
      if (close && close[1][0] === fence[0] && close[1].length >= fence.length) fence = null
      block = offset
      continue
    }
    const open = FENCE_OPEN.exec(line)
    if (open && !(open[1][0] === '`' && open[2].includes('`'))) {
      maskSpans(s, block, start, mask)
      fence = open[1]
      mask.fill(BLOCK_CODE, start, end + 1)
      block = offset
      continue
    }
    if (!line.trim()) {
      maskSpans(s, block, start, mask)
      block = offset
      blankBefore = true
      continue
    }
    const deep = /^(?: {4}|\t)/.test(line)
    if (deep && !inList && (blankBefore || indented)) {
      maskSpans(s, block, start, mask)
      mask.fill(BLOCK_CODE, start, end + 1)
      block = offset
      indented = true
      continue
    }
    indented = false
    if (LIST_LINE.test(line)) inList = true
    else if (blankBefore && !/^[ \t]/.test(line)) inList = false
    blankBefore = false
    if (BLOCK_LINE.test(line)) {
      maskSpans(s, block, start, mask)
      block = start
    }
  }
  maskSpans(s, block, s.length, mask)
  return mask
}

// ---------------------------------------------------------------------------
// Finding and rewriting marks.

/** Where each opening brace closes; a formula does not run across a blank line. */
function bracePairs(s: string): Map<number, number> {
  const pairs = new Map<number, number>()
  const open: number[] = []
  for (let i = 0; i < s.length; i++) {
    const c = s[i]
    if (c === '\\') i++
    else if (c === '{') open.push(i)
    else if (c === '}') {
      const from = open.pop()
      if (from !== undefined) pairs.set(from, i)
    } else if (c === '\n' && s[i + 1] === '\n') open.length = 0
  }
  return pairs
}

/** The marks in the order they open. `mask` is null for the source of one formula. */
function findMarks(s: string, mask: Uint8Array | null): Mark[] {
  const marks: Mark[] = []
  let pairs: Map<number, number> | null = null
  const outer: number[] = []
  for (const m of s.matchAll(OPENER)) {
    const from = m.index
    const code = mask ? mask[from] : PROSE
    if (code === BLOCK_CODE || escaped(s, from)) continue
    const after = from + m[0].length
    /** An opener without its end: it goes, what follows stays as words. */
    const broken = (body: number): Mark => ({ from, body, end: body, to: body, kind: null, formula: m[1] === undefined })
    if (m[1] !== undefined) {
      // Words hold no bracket, so this never reads into the next opener.
      let p = after
      while (p < s.length && s[p] !== '[' && s[p] !== ']' && s[p] !== '\n') p++
      const closed = s[p] === ']' && s[p + 1] === ']'
      // In inline code only a whole gender mark loses its brackets: [[1:2]] there is real code.
      if (code === INLINE_CODE && !(closed && isGender(kindOf(m[1])))) continue
      if (closed) {
        if (mask && mask[p] !== code) continue
        marks.push({ from, body: after, end: p, to: p + 2, kind: p > after ? kindOf(m[1]) : null, formula: false })
      } else if (s[p] === ']' && p === s.length - 1) {
        marks.push({ from, body: after, end: p, to: p + 1, kind: null, formula: false })
      } else {
        NEXT_OPENER.lastIndex = p
        if (p === s.length || s[p] === '\n' || NEXT_OPENER.test(s)) marks.push(broken(after))
      }
      continue
    }
    if (code === INLINE_CODE) continue
    if (s[after] !== '{') {
      marks.push(broken(after))
      continue
    }
    pairs ??= bracePairs(s)
    const end = pairs.get(after)
    if (end === undefined) {
      marks.push(broken(after + 1))
      continue
    }
    if (mask && mask[end] !== code) continue
    while (outer.length && outer[outer.length - 1] <= from) outer.pop()
    const kind = outer.length < MAX_NESTING ? (asLink(Number(m[2].trim())) ?? null) : null
    outer.push(end)
    marks.push({ from, body: after + 1, end, to: end + 1, kind, formula: true })
  }
  return marks
}

/** What replaces the opening and the closing syntax of a mark; null keeps it. */
type Change = (mark: Mark) => [open: string, close: string] | null

function rewrite(s: string, marks: Mark[], change: Change): string {
  const edits: [from: number, to: number, put: string][] = []
  for (const mark of marks) {
    const put = change(mark)
    if (!put) continue
    edits.push([mark.from, mark.body, put[0]], [mark.end, mark.to, put[1]])
  }
  edits.sort((a, b) => a[0] - b[0])
  let out = ''
  let at = 0
  for (const [from, to, put] of edits) {
    out += s.slice(at, from) + put
    at = to
  }
  return out + s.slice(at)
}

const ENDS_WITH_COMMAND = /\\[a-zA-Z]+$/

/** TeX would bind differently without the braces of the group a \hl made. */
function needsBrace(s: string, mark: Mark): boolean {
  // Cells and rows of an alignment cannot stand in a group.
  if (/&|\\\\/.test(s.slice(mark.body, mark.end))) return false
  let i = mark.from - 1
  while (i >= 0 && s[i] === ' ') i--
  if (s[i] === '^' || s[i] === '_' || s[i] === '}') return true
  if (ENDS_WITH_COMMAND.test(s.slice(Math.max(0, i - 32), i + 1))) return true
  return /[a-zA-Z]/.test(s[mark.to] ?? '') && ENDS_WITH_COMMAND.test(s.slice(Math.max(mark.body, mark.end - 32), mark.end))
}

/** The change that leaves only the words. */
function words(s: string, mark: Mark): [string, string] {
  return mark.formula && mark.end < mark.to && needsBrace(s, mark) ? ['{', '}'] : ['', '']
}

interface Read {
  s: string
  mask: Uint8Array
  marks: Mark[]
}

/** The text with its marks found; a half-arrived start at the end of a stream is already gone. */
function read(text: string, streaming = false): Read {
  let s = text.replace(/\r\n?/g, '\n')
  if (streaming) {
    const tail = HALF_TAIL.exec(s)
    if (tail && codeMask(s)[tail.index] === PROSE) s = s.slice(0, tail.index)
  }
  if (!MAY_MARK.test(s)) return { s, mask: new Uint8Array(0), marks: [] }
  const mask = codeMask(s)
  return { s, mask, marks: findMarks(s, mask) }
}

interface Options {
  /** More text is on its way. */
  streaming?: boolean
}

/** The words only: for every place that shows or copies a message as plain text. */
export function stripMarks(text: string, opts: Options = {}): string {
  const { s, marks } = read(text, opts.streaming)
  return rewrite(s, marks, (m) => words(s, m))
}

const hopeless = (m: Mark, mask: Uint8Array) => m.kind === null || mask[m.from] === INLINE_CODE

/** Keeps the marks that can be coloured; numbers 4 to 9 and broken marks become their words. */
export function normalize(text: string, opts: Options = {}): string {
  const { s, mask, marks } = read(text, opts.streaming)
  return rewrite(s, marks, (m) => (hopeless(m, mask) ? words(s, m) : null))
}

// ---------------------------------------------------------------------------
// Against a rainbow: a colour without a partner says nothing, and too much colour says nothing too.

/** The links that headings, long phrases and crowded paragraphs silence, and how often the rest occur. */
function weigh({ s, mask, marks }: Read): { german: boolean; quiet: Set<Mark>; counts: number[] } {
  const quiet = new Set<Mark>()
  const counts = [0, 0, 0, 0]
  const german = marks.some((m) => isGender(m.kind) && mask[m.from] === PROSE)
  if (!marks.length) return { german, quiet, counts }
  let next = 0
  let start = 0
  let offset = 0
  let links: Mark[] = []
  let syntax = 0
  let marked = 0

  function paragraph(end: number) {
    const all = end - start - syntax
    if (all > SHORT_PARAGRAPH && marked > all * CROWDED && !/^\s*\|/.test(s.slice(start, end))) {
      for (const m of links) quiet.add(m)
    } else {
      for (const m of links) counts[m.kind as Link]++
    }
    links = []
    syntax = 0
    marked = 0
  }

  for (const line of s.split('\n')) {
    const at = offset
    offset += line.length + 1
    if (!line.trim() && mask[at] !== BLOCK_CODE) {
      if (at > start) paragraph(at - 1)
      start = offset
      continue
    }
    const heading = /^#{1,6} /.test(line)
    while (next < marks.length && marks[next].from < offset) {
      const m = marks[next++]
      syntax += m.body - m.from + (m.to - m.end)
      if (!isLink(m.kind) || mask[m.from] !== PROSE) continue
      const length = m.end - m.body
      if (heading || (length > LONG_PHRASE && !/[$\\]/.test(s.slice(m.body, m.end)))) quiet.add(m)
      else {
        links.push(m)
        marked += length
      }
    }
  }
  if (s.length > start) paragraph(s.length)
  return { german, quiet, counts }
}

/**
 * The links that get a colour in a whole answer, as digits ("13"): those with two places or more,
 * counting the plots of the answer; none in an answer about German.
 */
export function linksShown(answer: string, partners: readonly Link[] = []): string {
  const { german, counts } = weigh(read(answer))
  if (german) return ''
  for (const link of partners) counts[link]++
  return [1, 2, 3].filter((n) => counts[n] >= 2).join('')
}

export interface CalmOptions extends Options {
  /** `linksShown` of the whole answer, when `text` is only a part of it. */
  shown?: string
}

/** `normalize`, then only the marks that help stay. Genders always stay. */
export function calm(text: string, opts: CalmOptions = {}): string {
  const found = read(text, opts.streaming)
  const { s, mask, marks } = found
  if (!marks.length) return s
  const shown = opts.shown ?? linksShown(s)
  const { quiet } = weigh(found)
  return rewrite(s, marks, (m) =>
    hopeless(m, mask) || (isLink(m.kind) && (quiet.has(m) || !shown.includes(String(m.kind)))) ? words(s, m) : null,
  )
}

/**
 * The source of one formula with its link marks turned into \htmlClass with the given class names,
 * or, without them, with every mark removed.
 */
export function colourTex(tex: string, className?: (link: Link) => string): string {
  if (!MAY_MARK.test(tex)) return tex
  return rewrite(tex, findMarks(tex, null), (m) => {
    if (!className || !isLink(m.kind) || m.end === m.to) return words(tex, m)
    const open = `\\htmlClass{${className(m.kind)}}{`
    return needsBrace(tex, m) ? [`{${open}`, '}}'] : [open, '}']
  })
}
