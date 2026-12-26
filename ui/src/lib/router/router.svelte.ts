// Hash-free client router: one reactive store, no URL changes while navigating.
// - `?route=plan/route&thread=t-ohm` on load opens that route (deep link for tests and the
//   comparison page), then the query is removed from the address.
// - The current route, thread and each area's last tab live in session demo storage, so a
//   reload keeps the place and every area reopens on its last tab (B3).
// - `focusToken` changes on area or thread changes, not on tab switches: Page.svelte focuses
//   its h1 on route changes, Tabs keeps focus on the tab (B4).
import { tick } from 'svelte'
import { content } from '../bridge/content'
import { demoStorage } from '../demo/storage'
import { lessonOfThread } from '../lessons/registry'
import { AREA_TABS, firstTab, formatRoute, parseRoute, tabsOf, type Area, type Route } from './routes'

const ROUTE_KEY = 'route'
const THREAD_KEY = 'thread'
const TABS_KEY = 'tabs'
const BEFORE_KEY = 'before-settings'

type TabMemory = Partial<Record<Area, string>>

function initialTabs(): TabMemory {
  const saved = demoStorage.getJson<TabMemory>(TABS_KEY, 'session') ?? {}
  const out: TabMemory = {}
  for (const [area, tabs] of Object.entries(AREA_TABS) as [Area, readonly string[]][]) {
    const t = saved[area]
    if (t && tabs.includes(t)) out[area] = t
  }
  return out
}

const START: Route = { area: 'start', tab: null }
/** Skills and Library are pages reached through Settings; leaving Settings leaves them too. */
const underSettings = (a: Area) => a === 'skills' || a === 'library'

class Router {
  area: Area = $state('start')
  tab: string | null = $state(null)
  threadId: string = $state(content.threads()[0].id)
  /** Increments on every area or thread change (not on tab changes). */
  focusToken = $state(0)
  /** Increments on every "new session" request: the start screen empties its field and takes focus. */
  freshToken = $state(0)
  /** Last token a page heading took focus for (PageHeading.svelte). Starts equal: no focus move on load. */
  focusHandled = 0
  #tabs: TabMemory = initialTabs()
  /** A thread asked for before the learner's data was loaded (one of their own topics). */
  #wanted: string | null = null

  /** The open section of Settings, or null. Settings are a window over the app: `area` and `tab`
   *  stay those of the page behind it. */
  settings: string | null = $state(null)
  /** The page that Skills or Library, pages under Settings, took the place of. */
  #before: Route | null = null

  /** What is in front: the section of Settings while they are open, else the page. */
  readonly path: string = $derived(
    formatRoute(this.settings ? { area: 'settings', tab: this.settings } : { area: this.area, tab: this.tab }),
  )
  /** The page, also while Settings are open over it. */
  readonly page: string = $derived(formatRoute({ area: this.area, tab: this.tab }))

  constructor() {
    if (typeof window === 'undefined') return
    const query = new URLSearchParams(window.location.search)
    const remembered = (a: Area) => this.#tabs[a] ?? null
    const route =
      parseRoute(query.get('route'), remembered) ??
      parseRoute(demoStorage.get(ROUTE_KEY, 'session'), remembered) ??
      ({ area: 'start', tab: null } satisfies Route)
    const thread = query.get('thread') ?? demoStorage.get(THREAD_KEY, 'session')
    if (thread && content.thread(thread)) this.threadId = thread
    else if (thread) this.#wanted = thread
    const before = parseRoute(demoStorage.get(BEFORE_KEY, 'session'), remembered)
    if (route.tab) this.#tabs[route.area] = route.tab
    if (route.area === 'settings') this.settings = route.tab
    // Opened again on Settings: the page they were over comes back behind them.
    const page = route.area !== 'settings' ? route : before && before.area !== 'settings' ? before : START
    this.area = page.area
    this.tab = page.tab
    if (underSettings(page.area)) this.#before = before
    if (query.has('route') || query.has('thread')) {
      window.history.replaceState(window.history.state, '', window.location.pathname)
    }
    this.#save()
  }

  /** Tab the area opens on: its last tab in this session, or its first tab. */
  tabFor(area: Area): string | null {
    const tabs = tabsOf(area)
    return tabs.length ? (this.#tabs[area] ?? firstTab(area)) : null
  }

  /** Opens an area (on its remembered tab unless one is given). Moves focus to the page heading. */
  go(area: Area, tab?: string) {
    const next = parseRoute(tab ? `${area}/${tab}` : area, (a) => this.tabFor(a))
    if (!next) return
    if (next.area === 'settings') return this.#openSettings(next.tab)
    // Every lesson is a page of its own, so the next one starts at its heading.
    const changed = next.area !== this.area || (next.area === 'course' && next.tab !== this.tab) || this.settings !== null
    if (!underSettings(next.area)) this.#before = null
    else if (!underSettings(this.area)) this.#before = { area: this.area, tab: this.tab }
    this.settings = null
    this.area = next.area
    this.tab = next.tab
    if (next.tab) this.#tabs[next.area] = next.tab
    if (changed) this.focusToken++
    this.#save()
  }

  #openSettings(tab: string | null) {
    this.settings = tab
    if (tab) this.#tabs.settings = tab
    if (underSettings(this.area)) {
      const page = this.#before ?? START
      this.#before = null
      this.area = page.area
      this.tab = page.tab
    }
    this.#save()
  }

  /** New session: the start screen with an empty topic field in focus (also when already there). */
  newSession() {
    const here = this.area === 'start'
    this.go('start')
    if (here) this.focusToken++
    this.freshToken++
  }

  /** Another section of the open Settings; focus stays where it is. */
  setSection(section: string) {
    if (this.settings === null || section === this.settings || !tabsOf('settings').includes(section)) return
    this.settings = section
    this.#tabs.settings = section
    this.#save()
  }

  /** Switches the tab of the current area; focus stays where it is (on the tab). */
  setTab(tab: string) {
    // From a scoped review the other pages of Review belong to the whole of it.
    if (this.area === 'review' && tabsOf('practice').includes(tab) && tab !== 'review') return this.go('practice', tab)
    if (!tabsOf(this.area).includes(tab) || tab === this.tab) return
    this.tab = tab
    this.#tabs[this.area] = tab
    this.#save()
  }

  /**
   * Once the learner's data is loaded or restored: the thread asked for at start, if it exists
   * now; a thread the restored data does not hold gives way to the first built-in topic.
   */
  settle() {
    const id = this.#wanted
    this.#wanted = null
    if (id && content.thread(id)) {
      this.threadId = id
      this.#save()
    } else if (!content.thread(this.threadId)) {
      this.threadId = content.threads()[0].id
      this.#save()
    }
  }

  /** Closes the Settings window; the page behind it was never left. */
  closeSettings() {
    if (this.settings === null) return
    this.settings = null
    this.#save()
  }

  /** Opens a lesson thread; the thread of a built-in lesson opens as the lesson's page. */
  openThread(id: string) {
    const lesson = lessonOfThread(id)
    if (lesson) return this.go('course', lesson)
    if (!content.thread(id)) return
    const changed = id !== this.threadId || this.area !== 'lesson' || this.settings !== null
    this.#before = null
    this.settings = null
    this.threadId = id
    this.area = 'lesson'
    this.tab = null
    if (changed) this.focusToken++
    this.#save()
  }

  /** Leaves a thread that is about to be deleted; resolves once its screen has saved and closed. */
  async leaveThread(id: string) {
    if (id !== this.threadId) return
    const open = this.area === 'lesson'
    this.threadId = content.threads()[0].id
    // Behind the Settings window the page changes quietly: the window stays.
    if (open && this.settings !== null) {
      this.area = 'start'
      this.tab = null
    } else if (open) this.newSession()
    this.#save()
    await tick()
  }

  #save() {
    const before = this.settings !== null ? this.page : this.#before ? formatRoute(this.#before) : ''
    demoStorage.set(BEFORE_KEY, before, 'session')
    demoStorage.set(ROUTE_KEY, this.path, 'session')
    demoStorage.set(THREAD_KEY, this.threadId, 'session')
    demoStorage.setJson(TABS_KEY, this.#tabs, 'session')
  }
}

export const router = new Router()
