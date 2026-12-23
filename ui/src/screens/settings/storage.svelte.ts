// Saving of what this window keeps in browser storage (theme, imported texts) with a visible
// status. Everything it keeps goes through `storage.save`, so a failed save (full or
// blocked browser storage, or the "Simulate failed save" test in Settings > Advanced) is shown the
// same way everywhere: a status in Settings > Data and an alert toast with Retry. Values that
// could not be saved stay in memory (`values`), so the screen keeps working and a backup taken
// now still contains them.
import { demoStorage } from '../../lib/demo/storage'
import { t } from '../../lib/i18n'
import { toast } from '../../lib/ui'
import { defaults, sanitize, type BackupKey } from './backup'

/** What this window keeps in browser storage itself: the theme (read before first paint) and
 * imported texts. Everything else is the learner's data in the store (lib/data). */
const LOCAL_KEYS: readonly BackupKey[] = ['theme', 'library.imported']

export type SaveStatus = 'saved' | 'failed' | 'unavailable'

const encode = (key: BackupKey, value: unknown) => (key === 'theme' ? String(value) : JSON.stringify(value))

function decode(key: BackupKey): unknown {
  if (key === 'theme') return sanitize('theme', demoStorage.get('theme') ?? undefined)
  const v = demoStorage.getJson<unknown>(key)
  return v === null ? undefined : sanitize(key, v)
}

function probe(): boolean {
  return demoStorage.set('probe', '1')
}

class SaveState {
  /** "Simulate failed save" is on: every save fails until Retry. */
  simulating = $state(false)
  /** Browser storage accepts writes (checked at start and after each failed write). */
  available = $state(probe())
  /** Keys whose latest value is not on disk yet. */
  pending: BackupKey[] = $state([])
  /** Latest value of every key written in this session (also those that could not be saved). */
  #values = new Map<BackupKey, unknown>()
  /** Increments after every save and restore, so views that show usage update. */
  revision = $state(0)
  #alertId: number | null = null
  #restoreListeners = new Set<() => void>()

  readonly status: SaveStatus = $derived(
    this.simulating || this.pending.length > 0 ? 'failed' : this.available ? 'saved' : 'unavailable',
  )

  /** Current value of a key: this session's value, else what is on disk, else undefined. */
  read(key: BackupKey): unknown {
    return this.#values.has(key) ? this.#values.get(key) : decode(key)
  }

  /** Saves a value. Returns false (and tells the learner) when it could not be saved. */
  save(key: BackupKey, value: unknown): boolean {
    this.#values.set(key, value)
    this.revision++
    const ok = !this.simulating && demoStorage.set(key, encode(key, value))
    if (ok) {
      this.pending = this.pending.filter((k) => k !== key)
      this.available = true
      return true
    }
    this.#fail(key)
    return false
  }

  /**
   * The theme control saves by itself. While saving is simulated that write must not count:
   * put back what was on disk (`before`) and record the new value as pending instead.
   */
  noteTheme(value: string, before: string | null) {
    if (!this.simulating) {
      // Written by the theme store: keep this session's copy in step with the disk.
      this.#values.set('theme', value)
      this.revision++
      return
    }
    demoStorage.set('theme', before ?? 'dark')
    this.save('theme', value)
  }

  #fail(key?: BackupKey) {
    if (key && !this.pending.includes(key)) this.pending = [...this.pending, key]
    if (!this.simulating) this.available = probe()
    const text = this.simulating || this.available ? t('settings.save.failed') : t('settings.save.unavailable')
    this.#alertId = toast.show(text, { tone: 'alert', action: { label: t('action.retry'), run: () => this.retry(false) } })
  }

  /** Starts the failure test of Settings > Advanced: saving fails until Retry. */
  simulateFailure() {
    this.simulating = true
    this.#fail()
  }

  /** Tries to write everything that is pending. */
  retry(dismissAlert = true): boolean {
    this.simulating = false
    if (dismissAlert && this.#alertId != null) toast.dismiss(this.#alertId)
    const keys = [...this.pending]
    const failed: BackupKey[] = []
    for (const key of keys) {
      if (!this.#values.has(key)) continue
      if (!demoStorage.set(key, encode(key, this.#values.get(key)))) failed.push(key)
    }
    this.available = failed.length === 0 ? probe() : false
    this.pending = failed
    if (this.status === 'saved') {
      toast.show(t('settings.save.recovered'))
      return true
    }
    this.#fail(failed[0])
    return false
  }

  /** What a backup contains: the saved values, and the defaults for what was never saved. */
  exportAll(): Partial<Record<BackupKey, unknown>> {
    return { ...defaults(), ...this.snapshot() }
  }

  /** Explicitly saved values only (the import dialog compares these). */
  snapshot(): Partial<Record<BackupKey, unknown>> {
    const out: Partial<Record<BackupKey, unknown>> = {}
    for (const key of LOCAL_KEYS) {
      const v = this.read(key)
      if (v !== undefined) out[key] = v
    }
    return out
  }

  /** Number of saved items and their size in characters (for the status line). */
  usage(): { items: number; chars: number } {
    let items = 0
    let chars = 0
    for (const key of LOCAL_KEYS) {
      const v = this.read(key)
      if (v === undefined) continue
      items++
      chars += encode(key, v).length
    }
    return { items, chars }
  }

  /** Writes restored values and tells every store to read again. */
  restore(values: Partial<Record<BackupKey, unknown>>): boolean {
    let ok = true
    for (const key of LOCAL_KEYS) if (key in values && !this.save(key, values[key])) ok = false
    for (const fn of this.#restoreListeners) fn()
    return ok
  }

  /** Stores register here to reload after a backup is restored. */
  onRestore(fn: () => void): () => void {
    this.#restoreListeners.add(fn)
    return () => this.#restoreListeners.delete(fn)
  }
}

export const storage = new SaveState()
