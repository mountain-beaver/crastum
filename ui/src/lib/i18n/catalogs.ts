// The catalogs. English is always here; another one is a file of its own, read when its language
// is chosen. The files are part of the app, so this works offline on the desktop.
import { en } from './en'
import { SOURCE, type Language } from './languages'

export type Messages = Readonly<Record<string, string>>

/** `<code>/index.ts`, each with one export: the whole catalog. */
const files = import.meta.glob<Record<string, Messages>>(['./*/index.ts', '!./en/index.ts'])
const loaded = new Map<Language, Messages>([[SOURCE, en]])

export const hasCatalog = (language: Language): boolean => loaded.has(language)
export const catalogOf = (language: Language): Messages => loaded.get(language) ?? en

/** Reads a catalog once. Rejects when its file cannot be read; the next call tries again. */
export async function loadCatalog(language: Language): Promise<void> {
  if (loaded.has(language)) return
  const read = files[`./${language}/index.ts`]
  if (!read) throw new Error(`i18n: no catalog for ${language}`)
  loaded.set(language, Object.values(await read())[0])
}
