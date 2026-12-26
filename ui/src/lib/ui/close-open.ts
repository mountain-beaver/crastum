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
export function codeMask(s: string): Uint8Array {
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
