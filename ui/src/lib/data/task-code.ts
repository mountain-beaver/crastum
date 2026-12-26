// A saved task is plain text. This finds the program and the traceback in it, so they can be
// shown in a window beside the question. When in doubt it stays text, byte for byte.

export type TaskPart = { type: 'text'; text: string } | { type: 'code' | 'trace'; lines: string[] }

const NUMBERED = /^(\d{1,4})(?:([ \t]+)(.*))?$/
const PY_SIGNAL =
  /^\s*(?:(?:def|class|for|while|if|elif|else|try|except|finally|with|return|import|from|print|yield|raise|break|continue|pass)\b|[A-Za-z_][\w.[\]'"]*\s*(?:[-+*/]?=|\())/
// Something only a program has. Without it numbered algebra ("x = 5", "y = x + 1") would pass.
const PY_ONLY =
  /^\s*(?:def \w+\(|class \w+.*:|for \w+.* in |(?:while|if|elif|with) .*:\s*$|(?:else|try|finally):|import \w+\s*$|from [\w.]+ import \w|return\b|print\()|(?:^|[^\w.])[A-Za-z_]\w+\.[A-Za-z_]\w+\(/
const TRACE_HEAD = 'Traceback (most recent call last):'
const TRACE_LAST = /^[A-Za-z_][\w.]*(?:: .*)?$/
const FENCE = /^```[\w+-]*\s*$/

/** A run of lines numbered 1, 2, 3 that reads like Python; its own numbers taken off. */
function numberedRun(lines: string[], at: number): string[] | null {
  const found: RegExpExecArray[] = []
  for (let i = at; i < lines.length; i++) {
    const m = NUMBERED.exec(lines[i])
    if (!m || Number(m[1]) !== found.length + 1) break
    found.push(m)
  }
  if (found.length < 2) return null
  const filled = found.filter((m) => m[3] !== undefined && m[3].trim() !== '')
  if (!filled.length) return null
  // The column where code starts; right for aligned and for single-space numbering.
  const base = Math.min(...filled.map((m) => m[1].length + m[2].length))
  const code = found.map((m) => m[0].slice(Math.max(base, m[1].length + 1)))
  const signals = code.filter((c) => c.trim() && PY_SIGNAL.test(c)).length
  return signals * 2 >= filled.length && code.some((c) => PY_ONLY.test(c)) ? code : null
}

function traceback(lines: string[], at: number): string[] | null {
  if (lines[at] !== TRACE_HEAD) return null
  let i = at + 1
  while (i < lines.length && /^[ \t]+\S/.test(lines[i])) i++
  if (i === at + 1 || i >= lines.length || !TRACE_LAST.test(lines[i])) return null
  return lines.slice(at, i + 1)
}

export function splitTask(prompt: string): TaskPart[] {
  const lines = prompt.replace(/\r\n?/g, '\n').split('\n')
  const parts: TaskPart[] = []
  let prose: string[] = []
  const flush = () => {
    const text = prose.join('\n').replace(/^\n+|\n+$/g, '')
    if (text) parts.push({ type: 'text', text })
    prose = []
  }
  for (let i = 0; i < lines.length; ) {
    if (FENCE.test(lines[i])) {
      const end = lines.indexOf('```', i + 1)
      if (end > i + 1) {
        flush()
        const inside = lines.slice(i + 1, end)
        const bare = numberedRun(inside, 0)
        parts.push({ type: 'code', lines: bare?.length === inside.length ? bare : inside })
        i = end + 1
        continue
      }
    }
    const code = numberedRun(lines, i)
    const trace = code ? null : traceback(lines, i)
    const block = code ?? trace
    if (block) {
      flush()
      parts.push({ type: code ? 'code' : 'trace', lines: block })
      i += block.length
    } else prose.push(lines[i++])
  }
  flush()
  return parts
}

export interface CodeTask {
  /** The file the task names, if it names one. */
  file: string | null
  blocks: { type: 'code' | 'trace'; lines: string[] }[]
  /** The words around the question (empty when the task has one piece of text). */
  lead: string
  question: string
}

/** A task with a program, or null: the prompt is shown as words. */
export function codeTask(prompt: string): CodeTask | null {
  const parts = splitTask(prompt)
  const blocks = parts.filter((p) => p.type !== 'text')
  // Two programs need the words between them to be told apart: they stay in the text.
  if (!blocks.length || blocks.filter((b) => b.type === 'code').length > 1) return null
  const texts = parts.flatMap((p) => (p.type === 'text' ? [p.text] : []))
  const named = /File "(?:[^"]*\/)?([^"/]+\.py)"/.exec(prompt) ?? /(?:^|[\s(«])([\w-]+\.py)\b/.exec(prompt)
  const asked = parts.at(-1)?.type === 'text' && texts.length > 1
  return {
    file: named?.[1] ?? null,
    blocks,
    lead: asked ? texts.slice(0, -1).join('\n') : '',
    question: asked ? texts[texts.length - 1] : texts.join('\n'),
  }
}

/** Kind of a token: comment, keyword, literal, the name being defined, or plain. */
export type TokenKind = 'com' | 'kw' | 'lit' | 'def' | ''
export type Token = [TokenKind, string]

const TOKEN = new RegExp(
  [
    /(#[^\n]*)/.source,
    /((?:\b[rRbBuUfF]{1,2})?(?:"""[\s\S]*?(?:"""|$)|'''[\s\S]*?(?:'''|$)|"(?:\\.|[^"\\\n])*"?|'(?:\\.|[^'\\\n])*'?))/.source,
    /\b(False|None|True|and|as|assert|async|await|break|class|continue|def|del|elif|else|except|finally|for|from|global|if|import|in|is|lambda|nonlocal|not|or|pass|raise|return|try|while|with|yield)\b/.source,
    /(\b\d[\d_]*(?:\.\d+)?(?:[eE][+-]?\d+)?\b)/.source,
    /([A-Za-z_\u0080-\uffff][\w\u0080-\uffff]*)/.source,
  ].join('|'),
  'g',
)

/** Python source to one list of tokens per line. The joined text equals the source. */
export function tokenizePython(source: string): Token[][] {
  const rows: Token[][] = [[]]
  const push = (kind: TokenKind, text: string) => {
    text.split('\n').forEach((piece, n) => {
      if (n) rows.push([])
      if (piece) rows[rows.length - 1].push([kind, piece])
    })
  }
  let end = 0
  let defining = false
  for (const m of source.matchAll(TOKEN)) {
    if (m.index > end) push('', source.slice(end, m.index))
    push(m[1] ? 'com' : m[2] || m[4] ? 'lit' : m[3] ? 'kw' : defining ? 'def' : '', m[0])
    defining = m[3] === 'def' || m[3] === 'class'
    end = m.index + m[0].length
  }
  push('', source.slice(end))
  return rows
}
