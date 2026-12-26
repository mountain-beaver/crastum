// What Ctrl+K lists for a query: six groups in a fixed order, with message search hits always
// last so arriving rows never shift the highlight. Before anything is typed it is calm: the
// latest topics and the actions.
import type { MessageSearchHit } from '../lib/bridge/wire'
import type { IconName } from '../lib/icons/icons'
import { matches } from '../screens/settings/text-match'

export type GroupId = 'topics' | 'notes' | 'models' | 'actions' | 'settings' | 'messages'

const ORDER: readonly GroupId[] = ['topics', 'notes', 'models', 'actions', 'settings', 'messages']

export interface Entry {
  key: string
  group: GroupId
  label: string
  meta?: string
  /** The keyboard shortcut of an action. */
  keys?: string[]
  icon: IconName
  /** Further text the query may hit. */
  more?: string
  /** Everyday words the entry is looked for by: a hit ranks after one in the name. */
  words?: readonly string[]
  run: () => void
}

export interface Group {
  id: GroupId
  entries: Entry[]
}

export const RECENT = 5
export const PER_GROUP = 8
export const MESSAGE_SEARCH_DELAY_MS = 150

/** `topics` entries arrive latest first. A match in the name comes before one elsewhere.
 *  `messages` entries are already matched and ordered by the host, and show only for a typed query. */
export function paletteGroups(query: string, entries: readonly Entry[], tag: string): Group[] {
  const typed = query.trim() !== ''
  return ORDER.map((id) => {
    let found = entries.filter((e) => e.group === id)
    if (id === 'messages') {
      found = typed ? found.slice(0, PER_GROUP) : []
    } else if (!typed) {
      found = id === 'topics' ? found.slice(0, RECENT) : id === 'actions' ? found : []
    } else {
      const named = found.filter((e) => matches(query, e.label, tag))
      const worded = found.filter((e) => !named.includes(e) && e.words?.some((w) => matches(query, w, tag)))
      const rest = found.filter((e) => !named.includes(e) && !worded.includes(e) && matches(query, `${e.label} ${e.meta ?? ''} ${e.more ?? ''}`, tag))
      found = [...named, ...worded, ...rest].slice(0, PER_GROUP)
    }
    return { id, entries: found }
  }).filter((g) => g.entries.length > 0)
}

/** Debounced, stale-safe runner for host `messageSearch` calls in the command palette. */
export class MessageSearchRunner {
  #seq = 0
  #timer: ReturnType<typeof setTimeout> | null = null
  #open = false
  readonly #search: (query: string) => Promise<readonly MessageSearchHit[]>
  /** `waiting`: the host has not answered for the typed words yet. */
  readonly #onHits: (hits: readonly MessageSearchHit[], waiting: boolean) => void
  readonly #delay: number

  constructor(
    search: (query: string) => Promise<readonly MessageSearchHit[]>,
    onHits: (hits: readonly MessageSearchHit[], waiting: boolean) => void,
    delay = MESSAGE_SEARCH_DELAY_MS,
  ) {
    this.#search = search
    this.#onHits = onHits
    this.#delay = delay
  }

  /** Updates the typed query while the dialog is open, or resets when closed. */
  update(open: boolean, query: string) {
    this.#open = open
    this.#seq++
    if (this.#timer !== null) {
      clearTimeout(this.#timer)
      this.#timer = null
    }
    const trimmed = query.trim()
    const asks = open && [...trimmed].length >= 2
    // Never keep stale rows visible for a query they do not match.
    this.#onHits([], asks)
    if (!asks) return
    const token = this.#seq
    this.#timer = setTimeout(() => {
      this.#timer = null
      void this.#search(trimmed).then(
        (hits) => {
          if (this.#open && this.#seq === token) this.#onHits(hits, false)
        },
        () => {
          if (this.#open && this.#seq === token) this.#onHits([], false)
        },
      )
    }, this.#delay)
  }

  /** Cancels any pending timer and invalidates in-flight requests. */
  stop() {
    this.update(false, '')
  }
}
