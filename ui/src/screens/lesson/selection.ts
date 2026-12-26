// Selection quote from a tutor reply (A1): turns a browser Range inside a tutor reply into plain
// text for the composer's excerpt attachment. Whole formulas come from their KaTeX TeX annotation,
// colour marks are stripped, a selection crossing two replies is cut to the first, and the result
// is clipped to MAX_QUOTE code points without splitting surrogate pairs.
import { stripMarks } from '../../lib/ui/meaning'
import { clip, printable } from './chat.svelte'

export const MAX_QUOTE = 600

const REPLY_SELECTOR = '[data-testid="tutor-reply"]'
const FORMULA_SELECTOR = '.math-inline, .math-display, .katex'
const CHROME_SELECTOR = '.sr-only, [data-testid="message-actions"], .actions, .suggestions, .code-head, button.copy'
const BLOCK_TAGS = new Set(['P', 'DIV', 'LI', 'H1', 'H2', 'H3', 'H4', 'H5', 'H6', 'BLOCKQUOTE', 'PRE', 'TR'])

function elementOf(node: Node): Element | null {
  return node instanceof Element ? node : node.parentElement
}

function replyOf(node: Node): HTMLElement | null {
  return elementOf(node)?.closest<HTMLElement>(REPLY_SELECTOR) ?? null
}

/** Outermost formula container inside `reply` that holds `node`, if any. */
function formulaOf(node: Node, reply: HTMLElement): Element | null {
  const el = elementOf(node)
  if (!el) return null
  const outer = el.closest('.math-inline, .math-display') ?? el.closest('.katex')
  return outer && reply.contains(outer) ? outer : null
}

function replaceFormulas(root: DocumentFragment, doc: Document): void {
  const nodes = [...root.querySelectorAll(FORMULA_SELECTOR)].filter((el) => !el.parentElement?.closest(FORMULA_SELECTOR))
  for (const el of nodes) {
    const ann = el.querySelector('annotation[encoding="application/x-tex"]') ?? el.querySelector('annotation')
    const raw = ann?.textContent ?? ''
    const tex = stripMarks(raw).trim()
    if (!tex) continue
    const display = el.classList.contains('math-display') || !!el.querySelector('.katex-display')
    const wrapped = tex.startsWith('$') && tex.endsWith('$') ? tex : display ? `$$${tex}$$` : `$${tex}$`
    el.replaceWith(doc.createTextNode(wrapped))
  }
}

function textFromFragment(root: Node): string {
  const out: string[] = []
  const walk = (node: Node) => {
    if (node.nodeType === Node.TEXT_NODE) {
      out.push(node.textContent ?? '')
      return
    }
    if (node.nodeType !== Node.ELEMENT_NODE && node.nodeType !== Node.DOCUMENT_FRAGMENT_NODE) return
    const tag = node instanceof Element ? node.tagName : ''
    if (tag === 'BR') {
      out.push('\n')
      return
    }
    const block = BLOCK_TAGS.has(tag)
    if (block && out.length > 0 && !out[out.length - 1].endsWith('\n')) out.push('\n')
    for (const child of node.childNodes) walk(child)
    if (block && out.length > 0 && !out[out.length - 1].endsWith('\n')) out.push('\n')
  }
  walk(root)
  return out
    .join('')
    .replace(/\r\n?/g, '\n')
    .replace(/[ \t]+\n/g, '\n')
    .replace(/\n[ \t]+/g, '\n')
    .replace(/[ \t]{2,}/g, ' ')
    .replace(/\n{3,}/g, '\n\n')
    .trim()
}

/** Extracts a clean quote from `range` if it starts inside a tutor reply; empty string otherwise. */
export function quoteOf(range: Range): string {
  if (range.collapsed) return ''
  const reply = replyOf(range.startContainer)
  if (!reply) return ''
  const r = range.cloneRange()
  if (!reply.contains(r.endContainer)) r.setEnd(reply, reply.childNodes.length)
  const startFormula = formulaOf(r.startContainer, reply)
  if (startFormula) r.setStartBefore(startFormula)
  const endFormula = formulaOf(r.endContainer, reply)
  if (endFormula) r.setEndAfter(endFormula)
  const frag = r.cloneContents()
  for (const el of frag.querySelectorAll(CHROME_SELECTOR)) el.remove()
  replaceFormulas(frag, reply.ownerDocument ?? document)
  const clean = printable(stripMarks(textFromFragment(frag))).trim()
  return clean ? clip(clean, MAX_QUOTE) : ''
}

/** Reads the active browser selection inside `root` (or the whole document) as a tutor quote. */
export function selectionQuote(root?: ParentNode | null): string {
  if (typeof window === 'undefined') return ''
  const sel = window.getSelection()
  if (!sel || sel.rangeCount === 0 || sel.isCollapsed) return ''
  const range = sel.getRangeAt(0)
  if (root && !root.contains(range.startContainer)) return ''
  return quoteOf(range)
}
