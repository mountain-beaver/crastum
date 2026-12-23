// The interface language (D-104): Auto follows the system, English and Russian are fixed choices.
// The choice is stored with the learner's preferences (App.svelte copies it here); every t()
// read inside a template or a $derived follows `locale.current`, so the switch needs no reload.
import type { Locale } from '../bridge/wire'

export type Language = 'en' | 'ru'

/** Date and number conventions of each language: English keeps the 24-hour clock and day first. */
const TAGS: Record<Language, string> = { en: 'en-GB', ru: 'ru-RU' }

/** The language Auto stands for: Russian on a Russian system, English on any other. */
export function languageOf(system: string | undefined): Language {
  return /^ru(-|$)/i.test(system ?? '') ? 'ru' : 'en'
}

// Outside a window (unit tests) there is no learner's system to follow.
const systemLanguage = (): Language => (typeof window === 'undefined' ? 'en' : languageOf(window.navigator?.language))

class LocaleStore {
  /** What the learner chose. */
  preference: Locale = $state('auto')
  #system: Language = $state(systemLanguage())
  /** The language on screen. */
  readonly current: Language = $derived(this.preference === 'auto' ? this.#system : this.preference)
  /** BCP 47 tag for Intl. */
  readonly tag: string = $derived(TAGS[this.current])

  constructor() {
    if (typeof window === 'undefined') return
    window.addEventListener('languagechange', () => {
      this.#system = systemLanguage()
    })
  }

  set(preference: Locale) {
    if (this.preference !== preference) this.preference = preference
  }
}

export const locale = new LocaleStore()
