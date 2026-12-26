// Source file helpers for the design lint tests (run by `vitest run src/lint`, gate step ui-design-lint).
import { readdirSync, readFileSync } from 'node:fs'
import { join, relative } from 'node:path'
import { fileURLToPath } from 'node:url'

export const SRC = fileURLToPath(new URL('..', import.meta.url))
export const TOKENS = join(SRC, 'lib/design/tokens.css')

export function sourceFiles(ext: string[]): { path: string; rel: string; text: string }[] {
  const out: { path: string; rel: string; text: string }[] = []
  for (const entry of readdirSync(SRC, { recursive: true, withFileTypes: true })) {
    if (!entry.isFile()) continue
    const path = join(entry.parentPath, entry.name)
    if (path.includes('/wasm/pkg/')) continue
    if (!ext.some((e) => entry.name.endsWith(e))) continue
    out.push({ path, rel: relative(SRC, path), text: readFileSync(path, 'utf8') })
  }
  return out
}

/** Contents of every <style> block of a .svelte file, or the whole file for .css. */
export function styleOf(file: { rel: string; text: string }): string {
  if (file.rel.endsWith('.css')) return file.text
  return [...file.text.matchAll(/<style[^>]*>([\s\S]*?)<\/style>/g)].map((m) => m[1]).join('\n')
}

/** Markup of a .svelte file without <script> and <style> blocks. */
export function markupOf(text: string): string {
  return text.replace(/<script[^>]*>[\s\S]*?<\/script>/g, '').replace(/<style[^>]*>[\s\S]*?<\/style>/g, '')
}

export function stripComments(css: string): string {
  return css.replace(/\/\*[\s\S]*?\*\//g, '')
}

/** `prop: value` declarations of a stylesheet (selectors and at-rules skipped). */
export function declarations(css: string): { prop: string; value: string }[] {
  const out: { prop: string; value: string }[] = []
  const clean = stripComments(css)
  // A declaration sits after `{` or `;` and ends at `;` or `}`.
  for (const m of clean.matchAll(/[{;]\s*(--[\w-]+|[a-zA-Z-]+)\s*:\s*([^;{}]+)(?=[;}])/g)) {
    out.push({ prop: m[1].toLowerCase(), value: m[2].trim() })
  }
  return out
}

export function parseColour(hex: string): [number, number, number] {
  let h = hex.replace('#', '')
  if (h.length === 3 || h.length === 4) h = [...h.slice(0, 3)].map((c) => c + c).join('')
  return [0, 2, 4].map((i) => parseInt(h.slice(i, i + 2), 16)) as [number, number, number]
}

export function luminance([r, g, b]: [number, number, number]): number {
  const lin = (c: number) => {
    const s = c / 255
    return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4
  }
  return 0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b)
}

export function contrast(a: string, b: string): number {
  const la = luminance(parseColour(a))
  const lb = luminance(parseColour(b))
  return (Math.max(la, lb) + 0.05) / (Math.min(la, lb) + 0.05)
}

/** Custom properties declared in the first rule whose selector matches `selector` exactly. */
export function block(css: string, selector: string): Record<string, string> {
  const clean = stripComments(css)
  const i = clean.indexOf(selector + ' {')
  if (i < 0) throw new Error(`tokens: no block for ${selector}`)
  const start = clean.indexOf('{', i)
  const end = clean.indexOf('}', start)
  const vars: Record<string, string> = {}
  for (const m of clean.slice(start + 1, end).matchAll(/(--[\w-]+)\s*:\s*([^;]+);/g)) vars[m[1]] = m[2].trim()
  return vars
}
