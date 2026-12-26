// What a topic of the web demo keeps on this device beside its conversation. Under a key of its
// own: a backup never holds it, and a damaged or full place here never harms the learner's data.
import { checkId, invalid } from './webstore-checks'
import type { AsideKey, PlacesPort } from './places'

export const ASIDE_KEY = 'atlas.aside'
const MAX_BYTES = 256 * 1024
const KEYS: readonly unknown[] = ['check', 'answer', 'points'] satisfies AsideKey[]

interface AsideStorage {
  getItem(key: string): string | null
  setItem(key: string, value: string): void
  removeItem(key: string): void
}

type Asides = Record<string, Partial<Record<AsideKey, unknown>>>

export interface AsideStore extends Pick<PlacesPort, 'threadAsideGet' | 'threadAsidePut'> {
  /** A deleted topic leaves nothing here. */
  forget(threadId: string): void
  /** Other data took the place of all topics. */
  clear(): void
}

/** `known` tells whether a topic is there: what others left behind goes with the next write. */
export function asideStore(storage: AsideStorage | null, known: (threadId: string) => boolean): AsideStore {
  let memory = '{}'

  const load = (): Map<string, Asides[string]> => {
    try {
      const all = JSON.parse((storage ? storage.getItem(ASIDE_KEY) : memory) ?? '{}') as unknown
      if (!all || typeof all !== 'object' || Array.isArray(all)) return new Map()
      return new Map(Object.entries(all as Asides).filter(([, v]) => !!v && typeof v === 'object'))
    } catch {
      return new Map()
    }
  }
  const save = (all: Map<string, Asides[string]>) => {
    const text = JSON.stringify(Object.fromEntries([...all].filter(([id, v]) => known(id) && Object.keys(v).length > 0)))
    if (storage) storage.setItem(ASIDE_KEY, text)
    else memory = text
  }
  const checked = (r: { thread_id: string; key: AsideKey }) => {
    if (!KEYS.includes(r.key)) throw invalid('key', 'is not kept beside a topic')
    return checkId('thread_id', r.thread_id)
  }

  return {
    threadAsideGet: async (r) => {
      const own = load().get(checked(r))
      return own && Object.hasOwn(own, r.key) ? own[r.key] : null
    },
    threadAsidePut: async (r) => {
      const id = checked(r)
      const text = JSON.stringify(r.value ?? null)
      if (new TextEncoder().encode(text).length > MAX_BYTES) throw invalid('value', 'is too large')
      const all = load()
      const own = { ...all.get(id) }
      if (r.value == null) delete own[r.key]
      else own[r.key] = JSON.parse(text)
      all.set(id, own)
      save(all)
    },
    forget: (threadId) => {
      const all = load()
      if (!all.delete(threadId)) return
      try {
        save(all)
      } catch {
        /* a storage that takes nothing: the next write leaves it out */
      }
    },
    clear: () => {
      memory = '{}'
      storage?.removeItem(ASIDE_KEY)
    },
  }
}
