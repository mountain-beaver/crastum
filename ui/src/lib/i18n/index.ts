import { en, type Catalog } from './en'
import { catalogOf } from './catalogs'
import { LANGUAGES, type Language, type PerLanguage } from './languages'
import { locale } from './locale.svelte'
import type { PluralBase } from './types'

export { LANGUAGES, languageInfo, type Language, type Locale, type PerLanguage } from './languages'
export { locale } from './locale.svelte'

/** Every message key; t() accepts only these. */
export type MessageKey = keyof Catalog

/** Names of the `{placeholders}` in a message, extracted from its literal type. */
type Placeholders<S extends string> = S extends `${string}{${infer P}}${infer Rest}` ? P | Placeholders<Rest> : never

/** Parameters of a message: required when it has placeholders, absent otherwise. */
export type ParamsOf<K extends MessageKey> = [Placeholders<Catalog[K]>] extends [never]
  ? []
  : [params: Record<Placeholders<Catalog[K]>, string | number>]

type Params = Readonly<Record<string, string | number>>

function fill(key: string, message: string, params: Params): string {
  return message.replace(/\{(\w+)\}/g, (_, name: string) => {
    if (!(name in params)) {
      throw new Error(`i18n: missing parameter "${name}" for "${key}"`)
    }
    return String(params[name])
  })
}

/**
 * Translates a key and fills `{name}` placeholders. Throws on a missing parameter. Follows the
 * language when read in a template or a $derived; a text stored in state keeps its language, so
 * store the key (or the facts) and translate where it is shown.
 */
export function t<K extends MessageKey>(key: K, ...args: ParamsOf<K>): string {
  return fill(key, catalogOf(locale.current)[key] ?? en[key], (args[0] ?? {}) as Params)
}

/** Message families written as `<base>.one` and `<base>.other` (English plural categories). */
export type PluralKey = PluralBase<Catalog>

/** Placeholders of a counted message besides `{count}`. */
type Extra<K extends PluralKey> = Exclude<Placeholders<Catalog[`${K}.other`]>, 'count'>

const plurals = Object.fromEntries(LANGUAGES.map((l) => [l.code, new Intl.PluralRules(l.tag)])) as Record<Language, Intl.PluralRules>

/**
 * Translates a counted message: `{count}` is filled in and the form follows the count and the
 * language ("1 topic", "2 topics"; Russian has one, few, many and, for fractions, other). A form
 * the catalog does not write out (`many` of a million in Spanish) is `.other`.
 */
export function tn<K extends PluralKey>(base: K, count: number, ...args: [Extra<K>] extends [never] ? [] : [params: Record<Extra<K>, string | number>]): string {
  const language = locale.current
  const catalog = catalogOf(language)
  const key = `${base}.${plurals[language].select(count)}`
  const message = catalog[key] ?? catalog[`${base}.other`] ?? en[`${base}.other` as MessageKey]
  return fill(key, message, { ...args[0], count })
}

/** A text of the content in the language on screen, in English when it is not translated. */
export function inLanguage<T>(texts: PerLanguage<T>): T {
  return texts[locale.current] ?? texts.en
}

/** A message kept in state: as a function it is worded again when the language changes. */
export type Say = string | (() => string)

/** The words of a kept message in the language on screen. */
export function spoken(say: Say | null): string | null {
  return typeof say === 'function' ? say() : say
}

// ------------------------------------------------------------------ dates and numbers

const formats = new Map<string, Intl.DateTimeFormat | Intl.NumberFormat>()

function cached<F extends Intl.DateTimeFormat | Intl.NumberFormat>(kind: string, options: object, make: (tag: string) => F): F {
  const key = `${kind} ${locale.tag} ${JSON.stringify(options)}`
  const have = formats.get(key)
  if (have) return have as F
  const made = make(locale.tag)
  formats.set(key, made)
  return made
}

/** A date in the language on screen. */
export function formatDate(date: Date | number, options: Intl.DateTimeFormatOptions): string {
  return cached('date', options, (tag) => new Intl.DateTimeFormat(tag, options)).format(date)
}

/** A number in the language on screen ("1,234.5" or "1 234,5"). Values inside formulas keep the point. */
export function formatNumber(value: number, options: Intl.NumberFormatOptions = {}): string {
  return cached('number', options, (tag) => new Intl.NumberFormat(tag, options)).format(value)
}
