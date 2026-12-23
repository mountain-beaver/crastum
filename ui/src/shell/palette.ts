// What Ctrl+K lists for a query: five groups in a fixed order. Before anything is typed it is
// calm: the latest topics and the actions.
import type { IconName } from '../lib/icons/icons'
import { matches } from '../screens/settings/text-match'

export type GroupId = 'topics' | 'notes' | 'models' | 'actions' | 'settings'

const ORDER: readonly GroupId[] = ['topics', 'notes', 'models', 'actions', 'settings']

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
  run: () => void
}

export interface Group {
  id: GroupId
  entries: Entry[]
}

export const RECENT = 5
export const PER_GROUP = 8

/** `topics` entries arrive latest first. A match in the name comes before one elsewhere. */
export function paletteGroups(query: string, entries: readonly Entry[], tag: string): Group[] {
  const typed = query.trim() !== ''
  return ORDER.map((id) => {
    let found = entries.filter((e) => e.group === id)
    if (!typed) found = id === 'topics' ? found.slice(0, RECENT) : id === 'actions' ? found : []
    else {
      const named = found.filter((e) => matches(query, e.label, tag))
      const rest = found.filter((e) => !named.includes(e) && matches(query, `${e.label} ${e.meta ?? ''} ${e.more ?? ''}`, tag))
      found = [...named, ...rest].slice(0, PER_GROUP)
    }
    return { id, entries: found }
  }).filter((g) => g.entries.length > 0)
}
