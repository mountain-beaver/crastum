import { en, type Catalog } from './en'
import { locale, type Language } from './locale.svelte'
import { ru } from './ru'
import type { PluralBase } from './types'

export { locale, type Language } from './locale.svelte'

/** Every message key; t() accepts only these. */
export type MessageKey = keyof Catalog

/** Names of the `{placeholders}` in a message, extracted from its literal type. */
type Placeholders<S extends string> = S extends `${string}{${infer P}}${infer Rest}` ? P | Placeholders<Rest> : never

/** Parameters of a message: required when it has placeholders, absent otherwise. */
export type ParamsOf<K extends MessageKey> = [Placeholders<Catalog[K]>] extends [never]
  ? []
  : [params: Record<Placeholders<Catalog[K]>, string | number>]

/** Both catalogs are bundled: the switch works offline and at once. */
const catalogs: Record<Language, Readonly<Record<string, string>>> = { en, ru }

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
  return fill(key, catalogs[locale.current][key] ?? en[key], (args[0] ?? {}) as Params)
}

/** Message families written as `<base>.one` and `<base>.other` (English plural categories). */
export type PluralKey = PluralBase<Catalog>

/** Placeholders of a counted message besides `{count}`. */
type Extra<K extends PluralKey> = Exclude<Placeholders<Catalog[`${K}.other`]>, 'count'>

const plurals: Record<Language, Intl.PluralRules> = { en: new Intl.PluralRules('en'), ru: new Intl.PluralRules('ru') }

/**
 * Translates a counted message: `{count}` is filled in and the form follows the count and the
 * language ("1 topic", "2 topics"; Russian has one, few, many and, for fractions, other).
 */
export function tn<K extends PluralKey>(base: K, count: number, ...args: [Extra<K>] extends [never] ? [] : [params: Record<Extra<K>, string | number>]): string {
  const language = locale.current
  const catalog = catalogs[language]
  const key = `${base}.${plurals[language].select(count)}`
  const message = catalog[key] ?? catalog[`${base}.other`] ?? en[`${base}.other` as MessageKey]
  return fill(key, message, { ...args[0], count })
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
