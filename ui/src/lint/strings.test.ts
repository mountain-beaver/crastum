// A4 / D-07: no hard-coded user-visible text in .svelte files. Text goes through t() from lib/i18n.
import { parse } from 'svelte/compiler'
import { describe, expect, it } from 'vitest'
import { sourceFiles } from './files'

/** Attributes whose static value is shown or announced to the learner. */
const VISIBLE_ATTRS = new Set([
  'aria-label', 'aria-description', 'aria-placeholder', 'aria-roledescription', 'aria-valuetext', 'title',
  'placeholder', 'alt', 'label', 'text', 'caption', 'heading', 'description', 'message', 'tooltip', 'hint',
  'fact', 'subtitle', 'shortcut', 'action', 'actionlabel', 'confirm', 'cancel', 'value-text', 'name-text',
])
/** Two or more letters in a row make a word; single symbols (θ, x, °, ·, −) and numbers are allowed. */
const WORD = /\p{L}{2,}/u

type Node = { type: string; data?: string; name?: string; value?: unknown; start: number; [k: string]: unknown }

export function hardCoded(source: string): string[] {
  const ast = parse(source, { modern: true }) as unknown as { fragment: Node }
  const out: string[] = []
  const visit = (node: unknown) => {
    if (!node || typeof node !== 'object') return
    if (Array.isArray(node)) return node.forEach(visit)
    const n = node as Node
    if (n.type === 'Text' && n.data && WORD.test(n.data)) out.push(`text "${n.data.trim().slice(0, 40)}"`)
    if (n.type === 'Attribute') {
      if (n.name && VISIBLE_ATTRS.has(n.name.toLowerCase()) && Array.isArray(n.value))
        for (const part of n.value as Node[])
          if (part.type === 'Text' && part.data && WORD.test(part.data)) out.push(`${n.name}="${part.data}"`)
      return
    }
    // Directives (class:, style:, bind:, on...) carry code or CSS, never visible text.
    if (typeof n.type === 'string' && n.type.endsWith('Directive')) return
    for (const [k, v] of Object.entries(n)) if (k !== 'parent' && k !== 'metadata' && typeof v === 'object') visit(v)
  }
  visit(ast.fragment)
  return out
}

describe('no hard-coded UI text in components', () => {
  it('detector', () => {
    expect(hardCoded('<p>Hello</p>')).toEqual(['text "Hello"'])
    expect(hardCoded('<button aria-label="Close">×</button>')).toEqual(['aria-label="Close"'])
    expect(hardCoded('<Button label="Save" />')).toEqual(['label="Save"'])
    expect(hardCoded('<p>{t("x")} · 55° θ = x</p>')).toEqual([])
    expect(hardCoded('<div class="row" data-testid="sidebar" role="dialog" style:color="var(--x)"></div>')).toEqual([])
    expect(hardCoded('<Row title="Weekly" />')).toEqual(['title="Weekly"'])
    expect(hardCoded('<script>const s = "Hello"</script><style>p { color: var(--a) }</style><p>{s}</p>')).toEqual([])
  })
  const files = sourceFiles(['.svelte'])
  it('finds the component files', () => expect(files.length).toBeGreaterThan(10))
  for (const file of files) {
    it(file.rel, () => {
      expect(hardCoded(file.text), `${file.rel}: move text to lib/i18n/en/*.ts and use t()`).toEqual([])
    })
  }
})
