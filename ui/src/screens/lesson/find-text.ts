// Pure text folding, DOM block reading, phrase matching and snippet building for Find in topic.
// Never mutates the message DOM: matches produce Range positions over existing text nodes.

/** Minimum Unicode code points in a trimmed query before searching starts. */
export const MIN_FIND_CHARS = 2

export interface FoldedText {
  /** Case-folded, whitespace-collapsed string with Russian "ё" folded to "е". */
  readonly folded: string
  /** UTF-16 start offset in the raw string for each UTF-16 code unit of `folded`. */
  readonly starts: Int32Array
  /** UTF-16 end offset (exclusive) in the raw string for each UTF-16 code unit of `folded`. */
  readonly ends: Int32Array
}

export interface TextSegment {
  readonly node: Text
  /** Start UTF-16 offset of this text node inside the block's `raw` string. */
  readonly offset: number
  readonly length: number
}

export interface IndexedBlock {
  readonly messageId: string
  /** 1-based index of the learner question this message belongs to (0 before any question). */
  readonly questionNumber: number
  readonly isQuestion: boolean
  readonly blockIndex: number
  readonly segments: readonly TextSegment[]
  readonly raw: string
  readonly folded: string
  /** Computed lazily on first match in this block so non-matching blocks allocate no maps. */
  map?: FoldedText
}

export interface SnippetParts {
  readonly before: string
  readonly match: string
  readonly after: string
}

export interface FindHit {
  readonly messageId: string
  readonly questionNumber: number
  readonly isQuestion: boolean
  readonly blockIndex: number
  readonly rawStart: number
  readonly rawEnd: number
  readonly range: StaticRange
  readonly snippet: SnippetParts
}

const BLOCK_TAGS = new Set([
  'P', 'DIV', 'LI', 'H1', 'H2', 'H3', 'H4', 'H5', 'H6', 'PRE', 'BLOCKQUOTE',
  'TD', 'TH', 'DT', 'DD', 'TR', 'UL', 'OL', 'DL', 'TABLE', 'THEAD', 'TBODY',
  'TFOOT', 'SECTION', 'ARTICLE', 'HEADER', 'FOOTER', 'ASIDE', 'NAV', 'HR', 'BR',
])

const EXCLUDED_TAGS = new Set([
  'BUTTON', 'SVG', 'FIGURE', 'MATH', 'SCRIPT', 'STYLE', 'NOSCRIPT', 'TEMPLATE',
  'CANVAS', 'INPUT', 'TEXTAREA', 'SELECT', 'AUDIO', 'VIDEO',
])

const EXCLUDED_CLASSES = new Set([
  'sr-only', 'code-head', 'katex', 'math-inline', 'math-display', 'failed-visual',
  'thinking', 'draft-line', 'footnote', 'who', 'suggestions', 'sent-attachment', 'note',
])

const EXCLUDED_TESTIDS = new Set([
  'message-actions', 'chat-error', 'scene-card', 'diagram-card', 'plot-card',
  'visual-failed', 'reply-waiting', 'reply-truncated', 'reply-source',
  'tutor-source', 'tutor-meter-line', 'tutor-failure',
])

const isAsciiSpace = (code: number) => code === 32 || (code >= 9 && code <= 13)
const isSpace = (code: number, ch: string) => (code < 128 ? isAsciiSpace(code) : /\s/.test(ch))

function foldPiece(cp: number, ch: string): string {
  if (cp < 128) return cp >= 65 && cp <= 90 ? String.fromCharCode(cp + 32) : ch
  if (cp === 0x0451 || cp === 0x0401) return '\u0435'
  const lower = ch.toLowerCase()
  return lower.includes('\u0451') ? lower.replaceAll('\u0451', '\u0435') : lower
}

/** Fast fold without position arrays: matches `foldWithMap(raw).folded` byte-for-byte. */
export function foldText(raw: string): string {
  let out = ''
  let i = 0
  let pendingSpace = false
  const len = raw.length
  while (i < len) {
    const cp = raw.codePointAt(i)!
    const step = cp > 0xffff ? 2 : 1
    const ch = step === 1 ? raw[i] : raw.slice(i, i + 2)
    if (isSpace(cp, ch)) {
      if (out.length > 0) pendingSpace = true
      i += step
      continue
    }
    if (pendingSpace) {
      out += ' '
      pendingSpace = false
    }
    out += foldPiece(cp, ch)
    i += step
  }
  return out
}

/** Folds `raw` while recording the exact raw UTF-16 span of every folded UTF-16 code unit. */
export function foldWithMap(raw: string): FoldedText {
  let out = ''
  const starts: number[] = []
  const ends: number[] = []
  let i = 0
  let wsStart = -1
  let wsEnd = -1
  const len = raw.length
  while (i < len) {
    const cp = raw.codePointAt(i)!
    const step = cp > 0xffff ? 2 : 1
    const ch = step === 1 ? raw[i] : raw.slice(i, i + 2)
    if (isSpace(cp, ch)) {
      if (out.length > 0) {
        if (wsStart < 0) wsStart = i
        wsEnd = i + step
      }
      i += step
      continue
    }
    if (wsStart >= 0) {
      out += ' '
      starts.push(wsStart)
      ends.push(wsEnd)
      wsStart = -1
      wsEnd = -1
    }
    const piece = foldPiece(cp, ch)
    out += piece
    for (let k = 0; k < piece.length; k++) {
      starts.push(i)
      ends.push(i + step)
    }
    i += step
  }
  return { folded: out, starts: Int32Array.from(starts), ends: Int32Array.from(ends) }
}

/** Normalises a typed query; returns empty string when shorter than `MIN_FIND_CHARS` code points. */
export function normalizeQuery(query: string): string {
  const trimmed = query.trim()
  if (countCodePoints(trimmed) < MIN_FIND_CHARS) return ''
  return foldText(trimmed)
}

export function countCodePoints(s: string): number {
  let n = 0
  for (let i = 0; i < s.length; ) {
    const cp = s.codePointAt(i)!
    i += cp > 0xffff ? 2 : 1
    n++
  }
  return n
}

function isExcludedElement(el: Element): boolean {
  if (EXCLUDED_TAGS.has(el.tagName.toUpperCase())) return true
  if ((el as HTMLElement).hidden || el.getAttribute('aria-hidden') === 'true') return true
  const testid = el.getAttribute('data-testid')
  if (testid && EXCLUDED_TESTIDS.has(testid)) return true
  if (el.classList.length > 0) {
    for (const cls of el.classList) {
      if (EXCLUDED_CLASSES.has(cls)) return true
    }
  }
  return false
}

/** Extracts visible text blocks from one rendered message element, leaving out chrome, drawings and math. */
export function readMessageBlocks(
  root: Element,
  messageId: string,
  questionNumber: number,
  isQuestion: boolean,
): IndexedBlock[] {
  const blocks: IndexedBlock[] = []
  let segments: TextSegment[] = []
  let raw = ''

  const flush = () => {
    if (!segments.length) return
    const folded = foldText(raw)
    if (folded) {
      blocks.push({
        messageId,
        questionNumber,
        isQuestion,
        blockIndex: blocks.length,
        segments,
        raw,
        folded,
      })
    }
    segments = []
    raw = ''
  }

  const walk = (node: Node) => {
    if (node.nodeType === 3) {
      const text = node as Text
      const data = text.data
      if (data.length > 0) {
        segments.push({ node: text, offset: raw.length, length: data.length })
        raw += data
      }
      return
    }
    if (node.nodeType !== 1) return
    const el = node as Element
    if (el !== root && isExcludedElement(el)) {
      flush()
      return
    }
    const isBlock = el !== root && BLOCK_TAGS.has(el.tagName)
    if (isBlock) flush()
    for (let child = el.firstChild; child; child = child.nextSibling) walk(child)
    if (isBlock) flush()
  }

  walk(root)
  flush()
  return blocks
}

/**
 * Spans `[rawStart, rawEnd)` across the block's text segments. Static on purpose: the browser updates every
 * live Range at each change of the page until it is collected, and thousands of matches slowed all typing.
 */
export function rangeInBlock(block: IndexedBlock, rawStart: number, rawEnd: number): StaticRange {
  const segs = block.segments
  let startSeg = segs[0]
  let endSeg = segs[segs.length - 1]
  for (let i = 0; i < segs.length; i++) {
    const s = segs[i]
    if (s.offset <= rawStart && rawStart < s.offset + s.length) {
      startSeg = s
      break
    }
  }
  for (let i = 0; i < segs.length; i++) {
    const s = segs[i]
    if (s.offset < rawEnd && rawEnd <= s.offset + s.length) {
      endSeg = s
      break
    }
  }
  return new StaticRange({
    startContainer: startSeg.node,
    startOffset: Math.max(0, Math.min(rawStart - startSeg.offset, startSeg.length)),
    endContainer: endSeg.node,
    endOffset: Math.max(0, Math.min(rawEnd - endSeg.offset, endSeg.length)),
  })
}

/** The one live Range, moved to whichever match is measured. */
let ruler: Range | undefined

/** Where a match is on the screen; null when its text has left the page or became shorter. */
export function rectOfRange(at: StaticRange): DOMRect | null {
  const { startContainer: start, endContainer: end } = at
  if (!start.isConnected || !end.isConnected) return null
  if (at.startOffset > (start.nodeValue ?? '').length || at.endOffset > (end.nodeValue ?? '').length) return null
  ruler ??= document.createRange()
  ruler.setStart(start, at.startOffset)
  ruler.setEnd(end, at.endOffset)
  const rect = ruler.getBoundingClientRect()
  // Do not keep a message of a closed topic alive.
  ruler.setStart(document, 0)
  ruler.collapse(true)
  return rect
}

const isLowSurrogate = (code: number) => code >= 0xdc00 && code <= 0xdfff

function isCombining(code: number): boolean {
  return (
    (code >= 0x0300 && code <= 0x036f) ||
    (code >= 0x1ab0 && code <= 0x1aff) ||
    (code >= 0x1dc0 && code <= 0x1dff) ||
    (code >= 0x20d0 && code <= 0x20ff) ||
    (code >= 0xfe20 && code <= 0xfe2f) ||
    code === 0x200d ||
    (code >= 0xfe0e && code <= 0xfe0f)
  )
}

function snapBoundary(s: string, index: number): number {
  let i = Math.max(0, Math.min(index, s.length))
  while (i > 0 && i < s.length && (isLowSurrogate(s.charCodeAt(i)) || isCombining(s.charCodeAt(i)))) i++
  return i
}

const collapseRun = (s: string) => s.replace(/\s+/g, ' ')

/** Builds plain-text snippet parts around `[rawStart, rawEnd)` without HTML interpolation. */
export function buildSnippet(raw: string, rawStart: number, rawEnd: number, lead = 28, tail = 90): SnippetParts {
  // Trim leading whitespace of the block so a match at the start never gets a leading ellipsis.
  let first = 0
  while (first < rawStart && /\s/.test(raw[first])) first++

  let a = Math.max(first, rawStart - lead)
  if (a > first) {
    a = snapBoundary(raw, a)
    const space = raw.indexOf(' ', a)
    if (space >= 0 && space < rawStart) {
      let next = space + 1
      while (next < rawStart && /\s/.test(raw[next])) next++
      if (next <= rawStart) a = next
    }
  }

  const end = snapBoundary(raw, Math.min(raw.length, rawEnd + tail))
  const beforeRaw = collapseRun(raw.slice(a, rawStart))
  const before = (a > first ? '…' : '') + (a > first ? beforeRaw.trimStart() : beforeRaw)
  const match = collapseRun(raw.slice(rawStart, rawEnd))
  const after = collapseRun(raw.slice(rawEnd, end)).trimEnd()
  return { before, match, after }
}

/** Finds non-overlapping matches of `needle` (already normalised) across `blocks` in page order. */
export function findInBlocks(blocks: readonly IndexedBlock[], needle: string): FindHit[] {
  if (!needle) return []
  const hits: FindHit[] = []
  const step = needle.length
  for (const block of blocks) {
    let at = block.folded.indexOf(needle)
    if (at < 0) continue
    const map = (block.map ??= foldWithMap(block.raw))
    while (at >= 0) {
      const rawStart = map.starts[at]
      const rawEnd = map.ends[at + step - 1]
      hits.push({
        messageId: block.messageId,
        questionNumber: block.questionNumber,
        isQuestion: block.isQuestion,
        blockIndex: block.blockIndex,
        rawStart,
        rawEnd,
        range: rangeInBlock(block, rawStart, rawEnd),
        // Built only for the rows that are shown.
        get snippet() {
          return buildSnippet(block.raw, rawStart, rawEnd)
        },
      })
      at = block.folded.indexOf(needle, at + step)
    }
  }
  return hits
}
