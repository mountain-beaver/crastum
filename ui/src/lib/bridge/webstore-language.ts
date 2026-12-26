// The interface languages that an earlier build of the web copy does not know. It takes any
// `locale` but `auto`, `en` and `ru` for damage, moves the whole of `atlas.store` aside and starts
// empty. So a newer language stands under a key of its own, as a choice of this browser, and the
// stored preferences name none meanwhile: an earlier build follows the system, and a backup says
// nothing about it. A `locale` that is there again was chosen later and counts more. The native
// store does the same (crates/store/src/device.rs).
import { isLanguage, type Language } from '../i18n/languages'
import type { Locale } from './wire'
import { fail } from './webstore-checks'

export const LANGUAGE_KEY = 'atlas.language'

const SHARED: readonly unknown[] = ['auto', 'en', 'ru'] satisfies Locale[]

/** A language every build reads: it stands in the preferences, their backups and restores. */
export const isShared = (v: unknown): v is Locale => SHARED.includes(v)
const isOwn = (v: unknown): v is Language => isLanguage(v) && !isShared(v)

interface Storage {
  getItem(key: string): string | null
  setItem(key: string, value: string): void
  removeItem(key: string): void
}

/** Writes one key of the browser storage; a refusal is a typed error. */
export function persist(storage: Storage, key: string, text: string) {
  try {
    storage.setItem(key, text)
  } catch (e) {
    const name = (e as { name?: string })?.name ?? ''
    if (name === 'QuotaExceededError' || name === 'NS_ERROR_DOM_QUOTA_REACHED')
      throw fail('storage_full', 'browser storage is full', { error: 'storage_full' }, true)
    throw fail('write_failed', 'the write failed', { error: 'write_failed' }, true)
  }
}

type Stored = { locale?: Locale }

export function ownLanguage(storage: Storage | null) {
  /** Without browser storage the choice lasts for this tab, like everything else. */
  let tab: Language | null = null

  function saved(): Language | null {
    if (!storage) return tab
    try {
      const v = storage.getItem(LANGUAGE_KEY)
      return isOwn(v) ? v : null
    } catch {
      return null
    }
  }

  function keep(language: Language | null) {
    if (!storage) tab = language
    else if (language) persist(storage, LANGUAGE_KEY, language)
    else {
      try {
        storage.removeItem(LANGUAGE_KEY)
      } catch {
        /* what is left counts only while the preferences name no language */
      }
    }
  }

  /** The language only this browser knows about; none while the preferences name one. */
  const of = (preferences: Stored): Language | null => (preferences.locale === undefined ? saved() : null)

  return {
    of,
    /**
     * Runs the change of the preferences that belongs to the choice `locale`. The key is written
     * first: if the change does not happen, the old choice still stands in the preferences.
     */
    choose<T>(locale: unknown, change: (own: boolean) => T): T {
      const own = isOwn(locale)
      const before = saved()
      if (own) keep(locale)
      try {
        const result = change(own)
        if (!own && locale !== undefined) keep(null)
        return result
      } catch (e) {
        if (own) keep(before)
        throw e
      }
    },
    /** After a restore: a backup that names a language answers for this browser too. */
    restored(before: Stored, now: Stored) {
      if (now.locale !== undefined || of(before) === null) keep(null)
    },
  }
}
