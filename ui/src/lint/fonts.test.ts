// The bundled mono subset covers every character the sources can put on screen, so a readout such
// as `φ = 35°` never mixes in a glyph from the platform monospace (polish review). A sign that
// JetBrains Mono lacks (superscript n, for one) is written another way (2^n).
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { brotliDecompressSync } from 'node:zlib'
import { describe, expect, it } from 'vitest'
import { SRC, sourceFiles } from './files'

/** Code points mapped to a glyph in the `cmap` of a WOFF2 font (formats 4 and 12). */
function woff2CodePoints(buf: Buffer): Set<number> {
  expect(buf.toString('latin1', 0, 4)).toBe('wOF2')
  const numTables = buf.readUInt16BE(12)
  const compressed = buf.readUInt32BE(20)
  let at = 48
  const base128 = () => {
    let v = 0
    for (let i = 0; i < 5; i++) {
      const b = buf[at++]
      v = v * 128 + (b & 0x7f)
      if (!(b & 0x80)) return v
    }
    throw new Error('bad UIntBase128')
  }
  let offset = 0
  let cmap: { offset: number; length: number } | undefined
  for (let i = 0; i < numTables; i++) {
    const flags = buf[at++]
    const index = flags & 0x3f
    let tag = index
    if (index === 0x3f) {
      tag = -1
      at += 4
    }
    const version = flags >> 6
    const length = base128()
    // glyf (10) and loca (11) are transformed at version 0; every other table at versions 1–3.
    const transformed = index === 10 || index === 11 ? version === 0 : version !== 0
    const stored = transformed ? base128() : length
    if (tag === 0) cmap = { offset, length }
    offset += stored
  }
  const data = brotliDecompressSync(buf.subarray(at, at + compressed))
  if (!cmap) throw new Error('no cmap')
  const t = data.subarray(cmap.offset, cmap.offset + cmap.length)
  const out = new Set<number>()
  const records = t.readUInt16BE(2)
  for (let r = 0; r < records; r++) {
    const sub = t.subarray(t.readUInt32BE(4 + r * 8 + 4))
    const format = sub.readUInt16BE(0)
    if (format === 4) {
      const segs = sub.readUInt16BE(6) / 2
      const ends = 14
      const starts = ends + segs * 2 + 2
      const deltas = starts + segs * 2
      const ranges = deltas + segs * 2
      for (let s = 0; s < segs; s++) {
        const end = sub.readUInt16BE(ends + s * 2)
        const start = sub.readUInt16BE(starts + s * 2)
        const delta = sub.readUInt16BE(deltas + s * 2)
        const range = sub.readUInt16BE(ranges + s * 2)
        for (let c = start; c <= end && c !== 0xffff; c++) {
          let glyph: number
          if (range === 0) glyph = (c + delta) & 0xffff
          else {
            const g = sub.readUInt16BE(ranges + s * 2 + range + (c - start) * 2)
            glyph = g === 0 ? 0 : (g + delta) & 0xffff
          }
          if (glyph !== 0) out.add(c)
        }
      }
    } else if (format === 12) {
      const groups = sub.readUInt32BE(12)
      for (let g = 0; g < groups; g++) {
        const start = sub.readUInt32BE(16 + g * 12)
        const end = sub.readUInt32BE(20 + g * 12)
        for (let c = start; c <= end; c++) out.add(c)
      }
    }
  }
  return out
}

describe('bundled mono font', () => {
  const read = (name: string) => woff2CodePoints(readFileSync(join(SRC, 'assets/fonts', name)))
  const mono = new Set([...read('jetbrains-mono.woff2'), ...read('jetbrains-mono-cyrillic.woff2')])

  it('has the scene symbols the reviews named', () => {
    for (const ch of 'θφρπΔλωΩ°−²³·×') expect(mono.has(ch.codePointAt(0)!), ch).toBe(true)
  })

  it('covers every character of the UI sources', () => {
    const used = new Set<string>()
    for (const f of sourceFiles(['.ts', '.svelte'])) {
      if (f.rel.endsWith('.test.ts') || f.rel.startsWith('lint/')) continue
      // Comments may use any character; only code and markup reach the screen.
      const text = f.text.replace(/\/\*[\s\S]*?\*\//g, '').replace(/<!--[\s\S]*?-->/g, '').replace(/^\s*\/\/.*$/gm, '')
      for (const ch of text) if (ch.codePointAt(0)! > 0x7e) used.add(ch)
    }
    const missing = [...used].filter((ch) => !mono.has(ch.codePointAt(0)!))
    expect(missing, `characters missing from jetbrains-mono*.woff2: ${missing.join(' ')}`).toEqual([])
  })
})
