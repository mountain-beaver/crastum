// The interface language (D-104): Auto follows the system, the others are fixed choices.
// The choice is stored with the learner's preferences (App.svelte copies it here); every t()
// read inside a template or a $derived follows `locale.current`, so the switch needs no reload.
import { untrack } from 'svelte'
import { hasCatalog, loadCatalog } from './catalogs'
import { SOURCE, languageInfo, languageOf, type Language, type Locale } from './languages'

// Outside a window (unit tests) there is no learner's system to follow.
const systemLanguage = (): Language => (typeof window === 'undefined' ? SOURCE : languageOf(window.navigator?.language))

class LocaleStore {
  /** What the learner chose. */
  preference: Locale = $state('auto')
  #system: Language = $state(systemLanguage())
  #shown: Language = $state(SOURCE)
  #failed: Language | null = $state(null)
  readonly #wanted: Language = $derived(this.preference === 'auto' ? this.#system : this.preference)
  /** The language on screen: the chosen one as soon as its catalog is read, until then the last. */
  readonly current: Language = $derived(this.#shown)
  /** The catalog of the chosen language is being read. The first screen waits for it. */
  readonly loading: boolean = $derived(this.#wanted !== this.#shown && this.#wanted !== this.#failed)
  /** BCP 47 tag for Intl. */
  readonly tag: string = $derived(languageInfo(this.#shown).tag)

  constructor() {
    this.#follow()
    if (typeof window === 'undefined') return
    window.addEventListener('languagechange', () => {
      this.#system = systemLanguage()
      this.#follow()
    })
    // A web page that lost its connection gets the missing catalog once it is back.
    window.addEventListener('online', () => this.#follow())
  }

  set(preference: Locale) {
    untrack(() => {
      if (this.preference !== preference) this.preference = preference
      this.#follow()
    })
  }

  /** Shows the wanted language, at once when its catalog is here. */
  #follow() {
    const want = this.#wanted
    if (hasCatalog(want)) {
      this.#show(want)
      return
    }
    void loadCatalog(want).then(
      // Another choice may have been made meanwhile: only the last one is shown.
      () => this.#wanted === want && this.#show(want),
      () => (this.#failed = want),
    )
  }

  #show(language: Language) {
    if (this.#shown !== language) this.#shown = language
    if (this.#failed !== null) this.#failed = null
  }
}

export const locale = new LocaleStore()
