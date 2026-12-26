// The quiet release check of the desktop app: once per start, never in the way. It says
// something only when there is a newer version; no answer is not an error.
import { createAppHost, type AppHost, type UpdateStatus } from '../bridge/app-host'
import { t } from '../i18n'
import { toast } from '../ui/toast.svelte'

/** The first check waits until the start is over. */
export const FIRST_CHECK_MS = 10_000

export class Updates {
  /** Whether Crastum asks by itself; null until read. */
  on: boolean | null = $state(null)
  last: UpdateStatus | null = $state(null)
  checking = $state(false)

  constructor(private host: AppHost = createAppHost()) {}

  start() {
    setTimeout(() => void this.#first(), FIRST_CHECK_MS)
  }

  async #first() {
    await this.#ask(false)
    if (this.last?.status === 'available') toast.show(t('settings.updates.available', { version: this.last.version ?? '' }))
  }

  async load() {
    this.on = await this.host.updatesOn().catch(() => null)
  }

  /** The learner asked: works with the automatic check off too. */
  check() {
    return this.#ask(true)
  }

  async set(on: boolean) {
    const before = this.on
    this.on = on
    try {
      await this.host.setUpdatesOn(on)
    } catch {
      this.on = before
      toast.show(t('settings.updates.notSaved'), { tone: 'alert' })
    }
  }

  async #ask(force: boolean) {
    if (this.checking) return
    this.checking = true
    try {
      this.last = await this.host.updateCheck(force)
    } catch {
      this.last = { status: 'unknown', version: null, url: null }
    } finally {
      this.checking = false
    }
  }
}

export const updates = new Updates()
