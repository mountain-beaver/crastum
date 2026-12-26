// Theme preference: Dark (default) / Light / Auto (D-25, D-51), saved in browser storage for
// first paint and with the learner's preferences in the store; applied to <html data-theme>. public/theme-init.js applies the saved value before first paint.
import { demoStorage } from '../demo/storage'

export type ThemePreference = 'dark' | 'light' | 'auto'
export type ColorScheme = 'dark' | 'light'

export const THEME_PREFERENCES: readonly ThemePreference[] = ['dark', 'light', 'auto']
const KEY = 'theme'

function isPreference(v: unknown): v is ThemePreference {
  return v === 'dark' || v === 'light' || v === 'auto'
}

function systemScheme(): ColorScheme {
  return typeof matchMedia === 'function' && matchMedia('(prefers-color-scheme: light)').matches ? 'light' : 'dark'
}

class Theme {
  /** What the learner chose. */
  preference: ThemePreference = $state('dark')
  /** What the system currently prefers (tracked for Auto). */
  #system: ColorScheme = $state('dark')
  /** The scheme on screen; canvases read their colours again when this changes. */
  readonly scheme: ColorScheme = $derived(this.preference === 'auto' ? this.#system : this.preference)

  constructor() {
    if (typeof document === 'undefined') return
    const attr = document.documentElement.getAttribute('data-theme')
    const saved = demoStorage.get(KEY)
    this.preference = isPreference(attr) ? attr : isPreference(saved) ? saved : 'dark'
    this.#system = systemScheme()
    if (typeof matchMedia === 'function') {
      matchMedia('(prefers-color-scheme: light)').addEventListener('change', () => {
        this.#system = systemScheme()
      })
    }
    // Another window changed the setting.
    window.addEventListener('storage', (e) => {
      if (e.key === 'atlas.demo.theme' && isPreference(e.newValue)) this.#apply(e.newValue)
    })
  }

  /** The theme saved for first paint in this browser, if any. */
  saved(): ThemePreference | null {
    const v = demoStorage.get(KEY)
    return isPreference(v) ? v : null
  }

  /** Sets and saves the preference. Returns false when it could not be saved. */
  set(preference: ThemePreference): boolean {
    this.#apply(preference)
    return demoStorage.set(KEY, preference)
  }

  #apply(preference: ThemePreference) {
    this.preference = preference
    const root = document.documentElement
    root.setAttribute('data-theme', preference)
    document.querySelector('meta[name="color-scheme"]')?.setAttribute('content', preference === 'auto' ? 'dark light' : preference)
  }
}

export const theme = new Theme()
