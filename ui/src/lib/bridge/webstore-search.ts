// Full-text message search for the web store, mirroring crates/store/src/search.rs:
// case-insensitive Unicode folding with Russian "ё" -> "е", all whitespace-separated
// query words in the same message, non-archived threads newest activity first (ignoring
// pinning), newest message first inside each thread, at most 3 per thread and 8 total.
import type * as W from './wire'
import { stripMarks } from '../ui/meaning'
import { invalid } from './webstore-checks'

const MAX_RESULTS = 8
const MAX_PER_THREAD = 3
const MAX_QUERY_CHARS = 200
const MIN_QUERY_CHARS = 2
const SNIPPET_CHARS = 90
const MAX_AHEAD = 2048

const fold = (s: string) => s.toLowerCase().replaceAll('\u0451', '\u0435')

const collapseWhitespace = (s: string) => s.trim().replace(/\s+/g, ' ')

function parseFenceOpen(line: string): { ch: string; len: number; info: string } | null {
  const rest = line.replace(/^[ \t]+/, '')
  const ch = rest[0]
  if (ch !== '`' && ch !== '~') return null
  let len = 0
  while (rest[len] === ch) len++
  if (len < 3) return null
  const info = rest.slice(len).trim()
  if (ch === '`' && info.includes('`')) return null
  return { ch, len, info }
}

function isFenceClose(line: string, ch: string, len: number): boolean {
  const t = line.trim()
  return t.length >= len && [...t].every((c) => c === ch)
}

function isTableSeparator(line: string): boolean {
  return line.includes('|') && line.includes('-') && /^[|\-: \t]+$/.test(line)
}

function isThematicBreak(line: string): boolean {
  const compact = line.replace(/[ \t]+/g, '')
  return compact.length >= 3 && (/^-+$/.test(compact) || /^\*+$/.test(compact) || /^_+$/.test(compact))
}

function stripBlockPrefixes(line: string): string {
  let s = line
  for (;;) {
    const before = s
    s = s.trimStart()
    if (s.startsWith('>')) {
      s = s.slice(1).replace(/^ /, '')
      continue
    }
    const heading = s.match(/^#{1,6} /)
    if (heading) {
      s = s.slice(heading[0].length)
      continue
    }
    if (/^[-*+] /.test(s)) {
      s = s.slice(2)
      continue
    }
    const ordered = s.match(/^\d{1,9}[.)] /)
    if (ordered) {
      s = s.slice(ordered[0].length)
      continue
    }
    if (s === before) return s
  }
}

/** The entities models write; the screen shows the character. */
const ENTITIES: Readonly<Record<string, string>> = { '&amp;': '&', '&lt;': '<', '&gt;': '>', '&quot;': '"', '&#39;': "'", '&nbsp;': ' ' }

/** Where the code opened by `run` backticks before `from` ends: at a run of the same length. */
function codeEnd(s: string, from: number, run: number): number {
  const limit = Math.min(s.length, from + MAX_AHEAD)
  let i = from
  while (i < limit) {
    let here = 0
    while (s[i + here] === '`' && here < MAX_AHEAD) here++
    if (here === run) return i
    i += here || 1
  }
  return -1
}

function parseMdLink(s: string, start: number): { label: string; next: number } | null {
  // What is read ahead is limited: a line of brackets is not read again from each one.
  const near = s.slice(start + 1, start + 1 + MAX_AHEAD).indexOf('](')
  if (near < 0) return null
  const close = start + 1 + near
  const label = s.slice(start + 1, close)
  let depth = 1
  for (let i = close + 2; i < Math.min(s.length, close + 2 + MAX_AHEAD); i++) {
    if (s[i] === '(') depth++
    else if (s[i] === ')') {
      depth--
      if (depth === 0) return { label, next: i + 1 }
    }
  }
  return null
}

function parseInlineMath(s: string, start: number): { tex: string; next: number } | null {
  const bodyStart = start + 1
  if (bodyStart >= s.length || /\s/.test(s[bodyStart])) return null
  let escaped = false
  const limit = Math.min(s.length, bodyStart + 512)
  for (let i = bodyStart; i < limit; i++) {
    const c = s[i]
    if (!escaped && c === '$') {
      const tex = s.slice(bodyStart, i)
      if (!tex.trim() || /\s$/.test(tex) || (i + 1 < s.length && /\d/.test(s[i + 1]))) return null
      return { tex, next: i + 1 }
    }
    escaped = !escaped && c === '\\'
  }
  return null
}

/** Stands in a line for a formula or the edge of a table cell. */
const CUT = '\u0000'

/** A line as the screen shows it. `cut`, when given, replaces formulas and the edges of table cells. */
function stripInlineMarkdown(s: string, cut = ''): string {
  let out = ''
  let i = 0
  while (i < s.length) {
    const c = s[i]
    if (cut && (s.startsWith('$$', i) || s.startsWith('\\(', i) || s.startsWith('\\[', i))) {
      const close = c === '$' ? '$$' : s[i + 1] === '(' ? '\\)' : '\\]'
      const end = s.indexOf(close, i + 2)
      if (end > 0) {
        out += cut
        i = end + 2
        continue
      }
    }
    if (c === '\\' && i + 1 < s.length && /[!"#$%&'()*+,\-./:;<=>?@[\\\]^_`{|}~]/.test(s[i + 1])) {
      out += s[i + 1]
      i += 2
      continue
    }
    if (c === '!' && s[i + 1] === '[') {
      const link = parseMdLink(s, i + 1)
      if (link) {
        out += stripInlineMarkdown(link.label, cut)
        i = link.next
        continue
      }
    }
    if (c === '[') {
      const link = parseMdLink(s, i)
      if (link) {
        out += stripInlineMarkdown(link.label, cut)
        i = link.next
        continue
      }
    }
    if (c === '`') {
      let run = 1
      while (s[i + run] === '`') run++
      const end = codeEnd(s, i + run, run)
      out += end < 0 ? s.slice(i, i + run) : s.slice(i + run, end)
      i = end < 0 ? i + run : end + run
      continue
    }
    if (c === '*') {
      if (s[i + 1] === '*') {
        i += 2
      } else {
        const prevSpace = i === 0 || /\s/.test(s[i - 1])
        const nextSpace = i + 1 >= s.length || /\s/.test(s[i + 1])
        if (prevSpace && nextSpace) out += '*'
        i++
      }
      continue
    }
    if (c === '~' && s[i + 1] === '~') {
      i += 2
      continue
    }
    if (c === '&') {
      const name = Object.keys(ENTITIES).find((n) => s.startsWith(n, i))
      out += name ? ENTITIES[name] : '&'
      i += name?.length ?? 1
      continue
    }
    if (c === '_') {
      // Inside a word (`snake_case`) and as a blank between spaces it is text.
      let run = 1
      while (s[i + run] === '_') run++
      const edge = (x: string | undefined) => x === undefined || /\s/.test(x)
      const inner = (x: string | undefined) => x !== undefined && /[0-9A-Za-z\u0080-\uffff]/.test(x)
      if ((inner(s[i - 1]) && inner(s[i + run])) || (edge(s[i - 1]) && edge(s[i + run]))) out += s.slice(i, i + run)
      i += run
      continue
    }
    if (c === '|') {
      out += cut || ' '
      i++
      continue
    }
    if (c === '$') {
      if (s[i + 1] === '$') {
        i += 2
        continue
      }
      const math = parseInlineMath(s, i)
      if (math) {
        out += cut || math.tex
        i = math.next
        continue
      }
    }
    out += c
    i++
  }
  return out
}

/** Cleans one non-fenced line of Markdown (already stripped of linked-meaning marks) to plain text. */
function cleanMarkdownLine(rawLine: string, cut = ''): string {
  const trimmed = rawLine.trim()
  if (!trimmed || isTableSeparator(trimmed) || isThematicBreak(trimmed)) return ''
  const line = stripBlockPrefixes(trimmed)
  // `[1]: https://…`: the screen shows nothing for it.
  if (!line || /^\[[^\]]*\]:\s+https?:\/\//.test(line)) return ''
  return collapseWhitespace(stripInlineMarkdown(line, cut))
}

/**
 * What to look for in a conversation for one line of Markdown (such as a saved reply in Notes): its
 * plain text, and of a line with formulas or table cells, which the search does not cross, the
 * longest piece between them.
 */
export function phraseOfLine(rawLine: string): string {
  const unmarked = stripMarks(rawLine.slice(0, MAX_AHEAD))
  if (parseFenceOpen(unmarked) || isTableSeparator(unmarked.trim())) return ''
  return cleanMarkdownLine(unmarked, CUT)
    .split(CUT)
    .map((piece) => piece.trim())
    .reduce((best, piece) => (piece.length > best.length ? piece : best), '')
}

function extractTutorPlain(body: string): string {
  const parts: string[] = []
  let fence: { ch: string; len: number; skip: boolean } | null = null

  for (const rawLine of stripMarks(body).split(/\r?\n/)) {
    if (fence) {
      if (isFenceClose(rawLine, fence.ch, fence.len)) {
        fence = null
      } else if (!fence.skip) {
        const collapsed = collapseWhitespace(rawLine)
        if (collapsed) parts.push(collapsed)
      }
      continue
    }
    const open = parseFenceOpen(rawLine)
    if (open) {
      const firstWord = open.info.split(/\s+/)[0] ?? ''
      fence = { ch: open.ch, len: open.len, skip: firstWord.toLowerCase() === 'atlas-visual' }
      continue
    }
    const plain = cleanMarkdownLine(rawLine)
    if (plain) parts.push(plain)
  }
  return parts.join(' ')
}

function isCombiningOrJoiner(cp: string): boolean {
  const code = cp.codePointAt(0) ?? 0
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

function makeSnippet(plain: string, words: readonly string[]): string {
  const chars = [...plain]
  const total = chars.length
  if (total <= SNIPPET_CHARS) return plain

  let folded = ''
  const origCharIdx: number[] = []
  for (let ci = 0; ci < total; ci++) {
    const piece = fold(chars[ci])
    folded += piece
    for (let k = 0; k < piece.length; k++) origCharIdx.push(ci)
  }
  origCharIdx.push(total)

  let firstFolded = Infinity
  for (const w of words) {
    const at = folded.indexOf(w)
    if (at >= 0 && at < firstFolded) firstFolded = at
  }
  const matchCi = Number.isFinite(firstFolded) ? Math.min(origCharIdx[firstFolded] ?? 0, total - 1) : 0

  const lead = Math.floor(SNIPPET_CHARS / 3)
  let start = Math.max(0, matchCi - lead)
  let end = Math.min(total, start + SNIPPET_CHARS)
  if (end === total) start = Math.max(0, total - SNIPPET_CHARS)

  if (start > 0) {
    if (!/\s/.test(chars[start - 1]) && !/\s/.test(chars[start])) {
      let next = start
      while (next < matchCi && !/\s/.test(chars[next])) next++
      while (next < matchCi && /\s/.test(chars[next])) next++
      if (next < matchCi) start = next
    }
    while (start < matchCi && /\s/.test(chars[start])) start++
    while (start > 0 && isCombiningOrJoiner(chars[start])) start--
  }

  if (end < total) {
    if (!/\s/.test(chars[end]) && !/\s/.test(chars[end - 1])) {
      let prev = end
      while (prev > matchCi && !/\s/.test(chars[prev - 1])) prev--
      while (prev > matchCi && /\s/.test(chars[prev - 1])) prev--
      if (prev > start + 10 && prev > matchCi) end = prev
    }
    while (end > start + 1 && /\s/.test(chars[end - 1])) end--
    while (end > start + 1 && end < total && isCombiningOrJoiner(chars[end])) end--
  }

  const slice = chars.slice(start, end).join('')
  return `${start > 0 ? '…' : ''}${slice}${end < total ? '…' : ''}`
}

/** Searches visible text of learner and tutor messages across non-archived threads. */
export function searchMessages(
  threads: readonly W.ThreadSummary[],
  messages: readonly W.Message[],
  query: string,
): W.MessageSearchHit[] {
  if ([...query].length > MAX_QUERY_CHARS) throw invalid('query', 'is too long')
  // eslint-disable-next-line no-control-regex
  if (/[\x00-\x08\x0b\x0c\x0e-\x1f\x7f]/.test(query)) throw invalid('query', 'must not contain control characters')
  const trimmed = query.trim()
  if ([...trimmed].length < MIN_QUERY_CHARS) return []

  const words = fold(trimmed).split(/\s+/).filter(Boolean)
  if (words.length === 0) return []

  const activeThreads = threads
    .filter((th) => !th.archived)
    .sort((a, b) => b.updated_utc - a.updated_utc || (a.id < b.id ? -1 : a.id > b.id ? 1 : 0))

  const byThread = new Map<string, W.Message[]>()
  for (const m of messages) {
    if (m.kind !== 'learner' && m.kind !== 'tutor') continue
    if (!m.body.trim()) continue
    let list = byThread.get(m.thread_id)
    if (!list) {
      list = []
      byThread.set(m.thread_id, list)
    }
    list.push(m)
  }

  const hits: W.MessageSearchHit[] = []
  for (const th of activeThreads) {
    const list = byThread.get(th.id)
    if (!list) continue
    list.sort((a, b) => b.ordinal - a.ordinal)
    let inThread = 0
    for (const m of list) {
      const plain = m.kind === 'learner' ? collapseWhitespace(m.body) : extractTutorPlain(m.body)
      if (!plain) continue
      const folded = fold(plain)
      if (!words.every((w) => folded.includes(w))) continue
      hits.push({
        thread_id: th.id,
        message_id: m.id,
        snippet: makeSnippet(plain, words),
      })
      inThread++
      if (hits.length >= MAX_RESULTS) return hits
      if (inThread >= MAX_PER_THREAD) break
    }
  }
  return hits
}
