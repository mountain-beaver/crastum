import { SUBJECTS } from '../bridge/places'
import { scopeOf } from './review-route'
import { LESSON_IDS } from '../lessons/registry'

// Route table of the shell (B3). A route is an area plus, for areas with
// tabs, one tab: `plan/route`, `skills/3`, `lesson`. The first tab is the default.
export const AREA_TABS = {
  subject: SUBJECTS,
  folder: [],
  // The review of one subject or folder (review-route.ts).
  review: [],
  lesson: [],
  // A built-in lesson with a live model (D-122): one tab per lesson.
  course: LESSON_IDS,
  // "What do you want to learn?" (D-67): the start of a new session.
  start: [],
  plan: ['map', 'route', 'confidence'],
  // Today's queue is the area; `training` holds the paused attempt and practice by topic.
  practice: ['review', 'training', 'results'],
  // The seven topic models, then the 3D solids.
  lab: ['sine', 'parabola', 'slope', 'harmonic', 'ohm', 'binary-search', 'powers-of-two', 'solids'],
  library: ['sources', 'notes', 'imported'],
  skills: ['0', '1', '2', '3', '4'],
  // `home` is the list of sections a narrow window opens on; a wide one shows them in the rail.
  settings: ['home', 'models', 'interface', 'data', 'privacy', 'advanced'],
  // Internal UI kit (primitives in their states); reachable only by link, not in navigation.
  kit: [],
} as const satisfies Record<string, readonly string[]>

export type Area = keyof typeof AREA_TABS
export type TabOf<A extends Area> = (typeof AREA_TABS)[A][number]

/** Areas listed in the sidebar navigation, in order (D-105). Settings is pinned separately, Start is
 *  reached through New topic, Library and Skills through Settings › Advanced. */
export const NAV_AREAS = ['practice', 'plan', 'lab'] as const satisfies readonly Area[]

export interface Route {
  area: Area
  /** Tab id, or null for areas without tabs. */
  tab: string | null
}

export function isArea(v: string): v is Area {
  return Object.hasOwn(AREA_TABS, v)
}

export function tabsOf(area: Area): readonly string[] {
  return AREA_TABS[area]
}

/** The tab an area opens on first. The plan opens as a route on a phone: a map needs room. */
export function firstTab(area: Area): string | null {
  if (area === 'plan' && typeof window !== 'undefined' && window.matchMedia?.('(max-width: 649px)').matches) return 'route'
  if (area === 'settings') return typeof window !== 'undefined' && window.matchMedia?.('(max-width: 959px)').matches ? 'home' : 'models'
  return tabsOf(area)[0] ?? null
}

/** Parses `area` or `area/tab`; unknown tabs fall back to `fallbackTab` or the first tab. */
export function parseRoute(path: string | null | undefined, fallbackTab?: (a: Area) => string | null): Route | null {
  if (!path) return null
  const [area, tab] = path.split('/', 2)
  if (!isArea(area)) return null
  if (area === 'folder') return tab && !path.includes('/', 7) ? { area, tab } : null
  if (area === 'review') return tab && scopeOf(tab) && path === `review/${tab}` ? { area, tab } : null
  if (area === 'subject' && (!tab || !tabsOf(area).includes(tab))) return null
  const tabs = tabsOf(area)
  if (tabs.length === 0) return { area, tab: null }
  if (tab && tabs.includes(tab)) return { area, tab }
  return { area, tab: fallbackTab?.(area) ?? firstTab(area) }
}

export function formatRoute(r: Route): string {
  return r.tab ? `${r.area}/${r.tab}` : r.area
}
