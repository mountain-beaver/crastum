// Demo storage: small UI preferences kept in the browser (or the desktop WebView) under the
// `atlas.demo.` prefix. Never throws: private modes and full quotas degrade to "not saved".
// public/theme-init.js reads `atlas.demo.theme` before first paint; keep the key in sync.

export const DEMO_PREFIX = 'atlas.demo.'

type Area = 'local' | 'session'

function store(area: Area): Storage | null {
  try {
    return area === 'local' ? window.localStorage : window.sessionStorage
  } catch {
    return null
  }
}

export const demoStorage = {
  get(key: string, area: Area = 'local'): string | null {
    try {
      return store(area)?.getItem(DEMO_PREFIX + key) ?? null
    } catch {
      return null
    }
  },
  /** Returns false when the value could not be stored. */
  set(key: string, value: string, area: Area = 'local'): boolean {
    try {
      const s = store(area)
      if (!s) return false
      s.setItem(DEMO_PREFIX + key, value)
      return true
    } catch {
      return false
    }
  },
  getJson<T>(key: string, area: Area = 'local'): T | null {
    const raw = demoStorage.get(key, area)
    if (raw == null) return null
    try {
      return JSON.parse(raw) as T
    } catch {
      return null
    }
  },
  setJson(key: string, value: unknown, area: Area = 'local'): boolean {
    return demoStorage.set(key, JSON.stringify(value), area)
  },
}
