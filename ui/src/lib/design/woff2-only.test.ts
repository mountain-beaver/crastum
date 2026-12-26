import { readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { describe, expect, it } from 'vitest'
import { katexWoff2, woff2Only } from './woff2-only'

const katex = fileURLToPath(new URL('../../../node_modules/katex/dist/katex.min.css', import.meta.url))

describe('KaTeX fonts', () => {
  const css = readFileSync(katex, 'utf8')
  const faces = (text: string) => text.match(/@font-face\{[^}]*\}/g) ?? []

  it('keeps one WOFF2 source in every face and no other format', () => {
    const faced = faces(woff2Only(css))
    expect(faced).toHaveLength(faces(css).length)
    for (const face of faced) expect(face.match(/url\([^)]*\)/g)).toEqual([expect.stringMatching(/\.woff2\)$/)])
  })

  it('is done by the build, to the KaTeX sheet only', () => {
    const transform = katexWoff2().transform as (code: string, id: string) => unknown
    expect(transform(css, katex)).toEqual({ code: woff2Only(css), map: null })
    expect(transform(css, '/src/app.css')).toBeNull()
    expect(readFileSync(fileURLToPath(new URL('../../../vite.config.ts', import.meta.url)), 'utf8')).toContain('katexWoff2()')
  })
})
