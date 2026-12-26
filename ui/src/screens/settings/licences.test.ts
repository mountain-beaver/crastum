// The list the app shows is the list docs/dependencies.md records, and the version it shows is
// the version of the app.
import { readFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'
import { version } from '../../../package.json'
import { ASSETS, LIBRARIES } from './licences'

const root = (path: string) => readFileSync(new URL(`../../../../${path}`, import.meta.url), 'utf8')

/** Rows of the runtime tables: everything but the build tools and the bundled assets. */
function recorded(): Map<string, string> {
  const out = new Map<string, string>()
  let shipped = false
  for (const line of root('docs/dependencies.md').split('\n')) {
    if (line.startsWith('## ')) shipped = line.startsWith('## Runtime') || line.startsWith('## Sync')
    if (!shipped || !line.startsWith('| `')) continue
    const cells = line.split('|').map((c) => c.trim())
    const [, name, pinned, source, licence] = cells
    // The workspace's own crates, what only tests use, and rows that repeat earlier ones.
    if (source === 'this repository' || pinned === 'as above' || /\(dev[,)]/.test(name)) continue
    const plain = (name.split(' (')[0].split(' in `')[0]).replaceAll('`', '')
    if (!out.has(plain)) out.set(plain, licence)
  }
  return out
}

describe('licences', () => {
  it('lists every shipped dependency with its recorded licence', () => {
    expect(Object.fromEntries(LIBRARIES)).toEqual(Object.fromEntries(recorded()))
  })

  it('names every bundled third-party asset', () => {
    const doc = root('docs/dependencies.md').split('## Bundled assets')[1]
    for (const [name, licence] of ASSETS) {
      const row = doc.split('\n').find((l) => l.includes(name.split(' ')[0]))
      expect(row, name).toContain(licence)
    }
  })

  it('shows the version the desktop app is built with', () => {
    expect(root('Cargo.toml')).toContain(`version = "${version}"`)
    expect(JSON.parse(root('desktop/tauri.conf.json')).version).toBe(version)
  })
})
