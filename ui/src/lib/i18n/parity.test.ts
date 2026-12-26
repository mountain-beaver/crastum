// Every translated catalog must match the English one file for file: the same keys, each plural
// form of its language for every counted message, and the same placeholders.
import { describe, expect, it } from 'vitest'
import { LANGUAGES, SOURCE } from './languages'

type Messages = Readonly<Record<string, string>>

/** The area files of each language, by code and file name. */
const areas = new Map<string, Map<string, Messages>>()
for (const [path, module] of Object.entries(import.meta.glob<Record<string, Messages>>(['./*/*.ts', '!./*/index.ts'], { eager: true }))) {
  const [, code, file] = path.split('/')
  if (!areas.has(code)) areas.set(code, new Map())
  areas.get(code)!.set(file.replace('.ts', ''), Object.assign({}, ...Object.values(module)) as Messages)
}
const english = areas.get(SOURCE)!

const holes = (text: string): string => [...new Set(text.match(/\{\w+\}/g) ?? [])].sort().join(' ')

/** Each expected key with the English text whose placeholders it must carry. */
function expected(messages: Messages, code: string, forms: readonly string[]): Map<string, string> {
  // `one` in Russian is also 21 and 31, and in Portuguese 0: there it needs the number even where
  // English leaves it out.
  const rules = new Intl.PluralRules(code)
  const onlyOne = [0, 21].every((n) => rules.select(n) !== 'one')
  const keys = new Map<string, string>()
  for (const [key, text] of Object.entries(messages)) {
    const base = key.replace(/\.(one|other)$/, '')
    const counted = base !== key && `${base}.one` in messages && `${base}.other` in messages
    if (!counted) keys.set(key, text)
    else for (const form of forms) keys.set(`${base}.${form}`, messages[form === 'one' && onlyOne ? `${base}.one` : `${base}.other`]!)
  }
  return keys
}

it('has a directory for every language and no other', () => {
  expect([...areas.keys()].sort()).toEqual(LANGUAGES.map((l) => l.code).sort())
})

describe.each(LANGUAGES.filter((l) => l.code !== SOURCE))('the $code catalog', ({ code, forms }) => {
  const translated = areas.get(code)!

  it('has the same files as the English one', () => {
    expect([...translated.keys()].sort()).toEqual([...english.keys()].sort())
  })

  it.each([...english.keys()])('%s: the same keys and placeholders, no empty text, no em dash', (name) => {
    const messages = translated.get(name)!
    const want = expected(english.get(name)!, code, forms)
    expect(Object.keys(messages).sort()).toEqual([...want.keys()].sort())
    expect([...want].filter(([key, text]) => holes(messages[key]!) !== holes(text)).map(([key]) => key)).toEqual([])
    expect(Object.entries(messages).filter(([, text]) => !text.trim() || text.includes('\u2014')).map(([key]) => key)).toEqual([])
  })
})
