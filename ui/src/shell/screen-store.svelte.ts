// Screens read as files of their own. A click must not wait for one, so they are read ahead: all
// of them once the first screen is up, and the one a control leads to when it is pointed at.
import type { Component } from 'svelte'
import type { Area } from '../lib/router/routes'

export type Loaders = Partial<Record<Area, () => Promise<{ default: Component }>>>

/** The new page a retry asks for: an engine remembers a failed import, and a style sheet that failed is not asked for again. */
export interface Page {
  /** False without a server, or when a new page would lose the learner's work. */
  canReload(): Promise<boolean>
  reload(): void
}

/** The controls that lead to another screen (test ids of Sidebar.svelte). */
const WAYS: Partial<Record<string, Area>> = { 'nav-practice': 'practice', 'nav-plan': 'plan', 'nav-map': 'plan', 'nav-lab': 'lab', 'nav-settings': 'settings' }

export function areaOfControl(target: EventTarget | null): Area | undefined {
  const id = target instanceof Element ? target.closest('[data-testid^="nav-"]')?.getAttribute('data-testid') : null
  return id ? WAYS[id] : undefined
}

export class ScreenStore {
  #loaders: Loaders
  #loaded: Partial<Record<Area, Component>> = $state.raw({})
  #failed: ReadonlySet<Area> = $state.raw(new Set<Area>())
  #reading = new Map<Area, Promise<void>>()

  constructor(loaders: Loaders, here: Partial<Record<Area, Component>> = {}) {
    this.#loaders = loaders
    this.#loaded = here
  }

  of(area: Area): Component | undefined {
    return this.#loaded[area]
  }

  failed(area: Area): boolean {
    return this.#failed.has(area)
  }

  /** Nothing to wait for: the screen is here, or it said it cannot be. */
  settled(area: Area): boolean {
    return !!this.#loaded[area] || this.#failed.has(area)
  }

  /** Reads the screen that is asked for; a refusal is kept and shown. */
  async load(area: Area): Promise<void> {
    try {
      await this.#read(area)
    } catch {
      this.#failed = new Set([...this.#failed, area])
    }
  }

  /** Reads a screen nobody asked for yet: a refusal is left for the visit to find. */
  async ahead(area: Area): Promise<void> {
    await this.#read(area).catch(() => undefined)
  }

  /** Every screen, one after another, once the first one had time to draw. Returns the stop. */
  readAhead(delay = 300): () => void {
    let stopped = false
    const wait = setTimeout(async () => {
      for (const area of Object.keys(this.#loaders) as Area[]) {
        if (stopped) return
        await this.ahead(area)
      }
    }, delay)
    return () => {
      stopped = true
      clearTimeout(wait)
    }
  }

  async retry(area: Area, page: Page): Promise<void> {
    if (await page.canReload()) page.reload()
    else await this.load(area)
  }

  #read(area: Area): Promise<void> {
    const load = this.#loaders[area]
    if (this.#loaded[area] || !load) return Promise.resolve()
    let reading = this.#reading.get(area)
    if (!reading) {
      reading = load().then((m) => {
        this.#loaded = { ...this.#loaded, [area]: m.default }
        this.#failed = new Set([...this.#failed].filter((a) => a !== area))
      })
      this.#reading.set(area, reading)
      const done = () => void this.#reading.delete(area)
      reading.then(done, done)
    }
    return reading
  }
}
