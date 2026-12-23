// Settings > Data, sync: what the status row says and offers, what the two-step form checks
// before it sends, and where a refusal is shown (docs/sync.md, "Failures" and "Commands").
import { toPortError } from '../../lib/bridge/port'
import type { SyncAccess, SyncConfig, SyncStatus, SyncTest } from '../../lib/bridge/sync'
import { errorLine } from '../../lib/data/errors'
import { momentText } from '../../lib/format'
import { t, tn, type MessageKey } from '../../lib/i18n'
import { en } from '../../lib/i18n/en'
import type { IconName } from '../../lib/icons/icons'

/** Shortest passphrase of a new vault, as the host counts it (desktop/src/sync/commands.rs). */
export const MIN_PASSPHRASE = 10

/** The line of a sync code; a code without one is an answer this version does not know. */
export function codeLine(code: string | null): string {
  const key = `settings.sync.code.${code}`
  return Object.hasOwn(en, key) ? (t as (k: MessageKey) => string)(key as MessageKey) : t('settings.sync.code.unexpected')
}

/** The reason of a refused sync command; null when something else failed. */
export function reasonOf(e: unknown): string | null {
  const err = toPortError(e)
  if (err.code !== 'sync') return null
  const reason = (err.detail as { reason?: unknown } | null | undefined)?.reason
  return typeof reason === 'string' ? reason : 'unexpected'
}

export function refusalLine(e: unknown): string {
  const reason = reasonOf(e)
  return reason === null ? errorLine(e) : codeLine(reason)
}

export interface SyncView {
  icon: IconName
  tone: 'good' | 'warning' | 'neutral'
  title: string
  /** What the learner must know; announced when it changes. */
  messages: string[]
  /** Details; not announced (the time of the last run moves every minute). */
  details: string[]
  run: 'now' | 'continue' | null
  access: 'connect' | 'edit' | 'reconnect' | null
  disconnect: boolean
  primary: 'run' | 'access' | null
}

export function statusView(status: SyncStatus, config: SyncConfig | null, now: number): SyncView {
  const base = { messages: [], details: [], run: null, access: null, disconnect: false, primary: null }
  if (status.state === 'off') {
    // The access of a closed connection is still in the keyring: its deletion failed.
    const kept = !!config && config.remembered && !config.configured
    return {
      ...base,
      icon: kept ? 'circle-alert' : 'refresh-cw',
      tone: kept ? 'warning' : 'neutral',
      title: t('settings.sync.off'),
      messages: [kept ? codeLine('keyring_failed') : t('settings.sync.offFact')],
      access: 'connect',
      disconnect: kept,
      primary: 'access',
    }
  }

  const messages: string[] = []
  const details: string[] = []
  if (status.last_synced_utc !== null)
    details.push(t('settings.sync.last', { when: momentText(new Date(status.last_synced_utc), new Date(now)) }))
  if (config?.bucket) details.push(t('settings.sync.bucket', { bucket: config.bucket }))
  if (status.waiting_out > 0) details.push(tn('settings.sync.waitingOut', status.waiting_out))
  if (status.state === 'waiting' || status.state === 'attention') messages.push(codeLine(status.code))
  if (status.state === 'paused_restore') {
    messages.push(t('settings.sync.pausedFact'))
    if (status.code !== null) messages.push(codeLine(status.code))
  }
  if (status.waiting_in > 0) details.push(tn('settings.sync.waitingIn', status.waiting_in))
  if (status.stopped.length > 0) {
    const count = status.stopped.length
    messages.push(tn('settings.sync.stopped', count, { reason: codeLine(status.stopped[0].code) }))
  }
  const view = { ...base, messages, details, disconnect: true }

  switch (status.state) {
    case 'idle': {
      const stopped = status.stopped.length > 0
      const synced = stopped ? 'settings.sync.idlePartly' : 'settings.sync.idle'
      const title = t(status.last_synced_utc === null ? 'settings.sync.idleNever' : synced)
      return { ...view, icon: stopped ? 'circle-alert' : 'circle-check', tone: stopped ? 'warning' : 'good', title, run: 'now', access: 'edit' }
    }
    case 'syncing':
      return { ...view, icon: 'refresh-cw', tone: 'neutral', title: t('settings.sync.syncing'), run: 'now', access: 'edit' }
    case 'waiting':
      return { ...view, icon: 'clock-3', tone: 'warning', title: t('settings.sync.waiting'), run: 'now', access: 'edit' }
    case 'attention': {
      // Without the access there is nothing to run.
      const locked = status.code === 'needs_credentials'
      const title = t('settings.sync.attention')
      return { ...view, icon: 'circle-alert', tone: 'warning', title, run: locked ? null : 'now', access: 'reconnect', primary: locked ? 'access' : null }
    }
    case 'paused_restore': {
      const paused = { ...view, icon: 'pause', tone: 'warning', title: t('settings.sync.paused') } as const
      // Entering the access goes on as well; without it there is nothing to continue with.
      return status.code === null
        ? { ...paused, run: 'continue', primary: 'run' }
        : { ...paused, run: status.code === 'needs_credentials' ? null : 'continue', access: 'reconnect', primary: 'access' }
    }
  }
}

export type Field = 'endpoint' | 'bucket' | 'region' | 'access_key_id' | 'secret_access_key' | 'passphrase' | 'repeat'

/** A refusal shown in the form; `field` is where focus goes, null for the message itself. */
export interface Problem {
  field: Field | null
  line: string
}

const FIELD_OF: Record<string, Field> = {
  invalid_endpoint: 'endpoint',
  invalid_bucket: 'bucket',
  bucket_missing: 'bucket',
  invalid_region: 'region',
  invalid_credentials: 'access_key_id',
  access_denied: 'access_key_id',
}

/** The first empty field of the first step; an empty region means "auto" to the host. */
export function accessProblem(access: SyncAccess): Problem | null {
  const needed = ['endpoint', 'bucket', 'access_key_id', 'secret_access_key'] as const
  const field = needed.find((name) => !access[name].trim())
  return field ? { field, line: t('settings.sync.form.missing') } : null
}

/** After "Check bucket": on to the passphrase, or the reason on the first step. */
export function afterTest(r: SyncTest): { step: 'passphrase'; vault: SyncTest['vault'] } | { step: 'access'; problem: Problem } {
  if (r.code === null) return { step: 'passphrase', vault: r.vault }
  return { step: 'access', problem: { field: FIELD_OF[r.code] ?? null, line: codeLine(r.code) } }
}

/** What the passphrase step refuses before anything is sent. */
export function passphraseProblem(vault: SyncTest['vault'], passphrase: string, repeat: string): Problem | null {
  const empty = !passphrase.trim()
  // An existing vault decides itself what opens it: only nothing at all is stopped here.
  if (vault === 'present') return empty ? { field: 'passphrase', line: t('settings.sync.form.existingTitle') } : null
  // Characters as the host counts them: code points, not UTF-16 units.
  if (empty || [...passphrase].length < MIN_PASSPHRASE)
    return { field: 'passphrase', line: t('settings.sync.form.short', { count: MIN_PASSPHRASE }) }
  return passphrase === repeat ? null : { field: 'repeat', line: t('settings.sync.form.mismatch') }
}

/** A refused connection, on the passphrase step. */
export function saveProblem(e: unknown): Problem {
  const reason = reasonOf(e)
  if (reason === 'short_passphrase') return { field: 'passphrase', line: t('settings.sync.form.short', { count: MIN_PASSPHRASE }) }
  if (reason === 'empty_passphrase') return { field: 'passphrase', line: t('settings.sync.form.existingTitle') }
  return { field: reason === 'wrong_passphrase' ? 'passphrase' : null, line: refusalLine(e) }
}
