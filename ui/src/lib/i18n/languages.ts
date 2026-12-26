// The languages of the interface (D-104), the only list of them: the picker, the detection, the
// plural forms, dates, numbers and `Locale` of the wire follow it. A language is one line here and
// a directory beside this file. The core keeps a copy of the codes (`Locale` in
// crates/store/src/model.rs, `UI_LANGUAGES` in crates/tutor/src/chat.rs; languages.test.ts compares).

/** Plural categories a catalog writes out. Any other category of Intl falls back to `.other`. */
export type PluralForm = 'one' | 'few' | 'many' | 'other'

interface LanguageInfo {
  /** BCP 47 code: the value of `<html lang>`, of the stored choice and of requests to the tutor. */
  code: string
  /** The name in the language itself: whoever cannot read the interface still finds it. */
  name: string
  /** Date and number conventions. English keeps the 24-hour clock and the day first. */
  tag: string
  forms: readonly PluralForm[]
}

export const LANGUAGES = [
  { code: 'en', name: 'English', tag: 'en-GB', forms: ['one', 'other'] },
  { code: 'ru', name: 'Русский', tag: 'ru-RU', forms: ['one', 'few', 'many', 'other'] },
  { code: 'de', name: 'Deutsch', tag: 'de-DE', forms: ['one', 'other'] },
  { code: 'es', name: 'Español', tag: 'es-ES', forms: ['one', 'other'] },
  { code: 'pt-BR', name: 'Português (Brasil)', tag: 'pt-BR', forms: ['one', 'other'] },
] as const satisfies readonly LanguageInfo[]

export type Language = (typeof LANGUAGES)[number]['code']

/** What the learner may choose: a language, or the one of the system. */
export type Locale = 'auto' | Language

/** The language every text exists in; what is not translated is shown in it. */
export const SOURCE: Language = 'en'

const byCode = Object.fromEntries(LANGUAGES.map((l) => [l.code, l])) as unknown as Readonly<Record<Language, LanguageInfo>>

export const languageInfo = (code: Language): LanguageInfo => byCode[code]
export const isLanguage = (code: unknown): code is Language => typeof code === 'string' && Object.hasOwn(byCode, code)

/**
 * The language Auto stands for: the one with the primary tag of the system (Spanish of any
 * country, Brazilian Portuguese also for `pt-PT`), English without one.
 */
export function languageOf(system: string | undefined): Language {
  const primary = (code: string) => code.toLowerCase().split('-')[0]
  return LANGUAGES.find((l) => primary(l.code) === primary(system ?? ''))?.code ?? SOURCE
}

/** Texts of content: always in English, in other languages as far as they are written. */
export type PerLanguage<T> = Readonly<{ en: T } & Partial<Record<Language, T>>>
