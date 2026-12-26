// One reply on the page while its text grows. What did not change stays the very same nodes: the end
// of a reply costs no second drawing, and a selection, a table's scroll or focus on a Copy button
// survive. New nodes come only from `Pieces.nodes`, that is out of the sanitizer (rich-text.ts).
import { t } from '../i18n'
import { closeOpen } from './close-open'
import { readRichText, sameFormula, typeset, type Pieces } from './rich-text'

export interface ShowOptions {
  streaming: boolean
  links: 'on' | 'off'
  /** `linksShown` of the whole answer. */
  shown: string
}

function sameAttributes(a: Element, b: Element): boolean {
  return a.attributes.length === b.attributes.length && [...a.attributes].every((at) => b.getAttribute(at.name) === at.value)
}

const language = (codeHead: Element) => codeHead.querySelector('.code-lang')?.textContent

/** Makes `old` show what the sanitized `next` shows, in place; false when it has to be replaced. */
function morph(old: Node, next: Node): boolean {
  if (old instanceof Text && next instanceof Text) {
    if (old.data === next.data) return true
    // Added at the end, new words leave a selection in the text alone.
    if (next.data.startsWith(old.data)) old.appendData(next.data.slice(old.length))
    else old.data = next.data
    return true
  }
  if (!(old instanceof Element && next instanceof Element) || old.localName !== next.localName) return false
  const formula = sameFormula(old, next)
  if (formula !== undefined) return formula
  if (!sameAttributes(old, next)) return false
  // Its Copy button may say "Copied" now.
  if (old.classList.contains('code-head')) return language(old) === language(next)
  morphAll(old, [...old.childNodes], [...next.childNodes], null)
  return true
}

/** Puts `next` in the place of `old`, neighbours in `parent` before `end`. Returns the nodes shown now. */
function morphAll(parent: Node, old: readonly Node[], next: readonly Node[], end: Node | null): Node[] {
  const shown = next.map((node, i) => {
    const was = old.at(i)
    if (was && morph(was, node)) return was
    typeset(node)
    if (was) parent.replaceChild(node, was)
    else parent.insertBefore(node, end)
    return node
  })
  for (const gone of old.slice(next.length)) parent.removeChild(gone)
  return shown
}

interface Shown {
  key: string
  nodes: Node[]
}

/**
 * Up to where the text can be left alone while more arrives. Only whole paragraphs: a loose list,
 * an open fence or a formula stays in the tail.
 */
function boundary(tail: string): number {
  const at = tail.lastIndexOf('\n\n')
  if (at < 0 || !tail.slice(at + 2).trim()) return 0
  const before = tail.slice(0, at + 2)
  if (/(?:^|\n)(?: {4}|\t| {0,3}(?:[-+*]|\d{1,9}[.)])\s)/.test(tail.slice(at + 2))) return 0
  return closeOpen(before) === before ? before.length : 0
}

export class RichDrawing {
  readonly #host: Element
  #shown: Shown[] = []
  /** The text that is not read again while the reply streams, and how many pieces it made. */
  #prefix = ''
  #fixed = 0
  /** Labels and colours of the last drawing. */
  #labels = ''
  #palette = ''

  constructor(host: Element) {
    this.#host = host
  }

  show(text: string, options: ShowOptions): void {
    const labels = [t('lesson.rich.code'), t('lesson.rich.copyCode'), t('lesson.rich.table')].join('\n')
    if (labels !== this.#labels) {
      // Another language of the interface: the pieces hold its words.
      this.#labels = labels
      this.#shown = []
      this.#host.replaceChildren()
    }
    const palette = options.links + options.shown
    // A link definition can change the paragraphs before it, and only the whole text is sure to be
    // right: the final drawing reads all of it. What is right already is not drawn again.
    const cache = options.streaming && !/^ {0,3}\[[^\n]+\]:/m.test(text)
    if (!cache || palette !== this.#palette || !text.startsWith(this.#prefix) || !this.#shown.length) {
      this.#prefix = ''
      this.#fixed = 0
      this.#palette = palette
    }
    const tail = text.slice(this.#prefix.length)
    const cut = cache ? boundary(tail) : 0
    if (cut) {
      const done = readRichText(tail.slice(0, cut), options)
      this.#draw([done, readRichText(tail.slice(cut), options)])
      this.#prefix += tail.slice(0, cut)
      this.#fixed += done.keys.length
    } else this.#draw([readRichText(tail, options)])
  }

  /** Shows the pieces of `parts` after the fixed ones. */
  #draw(parts: readonly Pieces[]) {
    const old = this.#shown.slice(this.#fixed)
    const keys = parts.flatMap((p) => p.keys)
    let head = 0
    while (head < old.length && head < keys.length && old[head].key === keys[head]) head++
    let tail = 0
    const most = Math.min(old.length, keys.length) - head
    while (tail < most && old[old.length - 1 - tail].key === keys[keys.length - 1 - tail]) tail++

    const fresh = nodesOf(parts, head, keys.length - tail)
    const changed = old.slice(head, old.length - tail)
    const after = old.slice(old.length - tail)
    // Where new nodes of piece `i` go: before the next node that is on the page already.
    const next = (i: number) => [...changed.slice(i + 1), ...after].find((p) => p.nodes.length)?.nodes[0] ?? null
    const drawn = fresh.map((nodes, i) => ({ key: keys[head + i], nodes: morphAll(this.#host, changed.at(i)?.nodes ?? [], nodes, next(i)) }))
    for (const { nodes } of changed.slice(fresh.length)) for (const node of nodes) this.#host.removeChild(node)
    this.#shown = [...this.#shown.slice(0, this.#fixed + head), ...drawn, ...after]
  }
}

/** The nodes of the pieces [from, to), counted over all `parts`. */
function nodesOf(parts: readonly Pieces[], from: number, to: number): Node[][] {
  let start = 0
  return parts.flatMap((part) => {
    const at = start
    start += part.keys.length
    return part.nodes(Math.max(0, from - at), Math.max(0, to - at))
  })
}
