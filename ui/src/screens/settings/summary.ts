// What Settings says about the real state: the dots of the rail, the lines of the narrow list and
// the first sentences of Privacy. Facts in, words out; nothing here reads a store.
import type { ConsentPolicy, ProviderView, TutorConfig } from '../../lib/bridge/tutor'
import type { SyncConfig, SyncStatus } from '../../lib/bridge/sync'
import type { Inventory, StudyMode, Theme } from '../../lib/bridge/wire'
import type { ModelStatus } from '../../lib/data/tutor.svelte'
import { relativeTime } from '../../lib/format'
import { locale, t, tn, type Language } from '../../lib/i18n'
import { statusView } from './sync-form'

/** Language names are always written in their own language. */
export const LANGUAGE_NAMES: Record<Language, string> = { en: 'English', ru: '\u0420\u0443\u0441\u0441\u043a\u0438\u0439' }

export type Mark = 'good' | 'warning' | null

export function modelMark(status: ModelStatus): Mark {
  if (status === 'ready') return 'good'
  return status === 'local' ? null : 'warning'
}

/** `failed`: something on this computer or in reading the sync did not work. */
export function syncMark(status: SyncStatus | null, failed: boolean): Mark {
  if (failed) return 'warning'
  if (!status || status.state === 'off') return null
  const waits = status.waiting_in > 0 || status.stopped.length > 0
  if (waits || status.state === 'waiting' || status.state === 'attention' || status.state === 'paused_restore') return 'warning'
  // Changes on their way are neither a problem nor in sync yet: no mark for that moment.
  return status.state === 'idle' && status.last_synced_utc !== null && status.waiting_out === 0 ? 'good' : null
}

export function markLabel(mark: Exclude<Mark, null>, of: 'models' | 'data'): string {
  if (mark === 'warning') return t('settings.mark.attention')
  return t(of === 'models' ? 'settings.mark.ready' : 'settings.mark.synced')
}

// ------------------------------------------------------------------ who answers

export interface ModelState {
  web: boolean
  /** The model settings were read, or reading them ended. */
  ready: boolean
  config: TutorConfig | null
}

export function policyLine(policy: ConsentPolicy): string {
  return t(`settings.answers.policy.${policy}`)
}

export function modelHomeLine(s: ModelState, active: ProviderView | undefined, status: ModelStatus): string {
  if (s.web) return t('settings.home.web')
  if (!s.config) return t(s.ready ? 'settings.home.modelFailed' : 'settings.home.loading')
  if (!active) return t('settings.home.noModel')
  const name = active.label
  if (status === 'attention') return t('settings.home.needsKey', { name })
  if (status === 'signIn') return t('settings.home.needsSignIn', { name })
  if (status === 'failed') return t('settings.home.testFailed', { name })
  return t(`settings.home.policy.${active.consent_policy}`, { name })
}

/** The providers any job is bound to: these are where questions can go. */
export function destinations(config: TutorConfig): ProviderView[] {
  const ids = [config.slots.cheap, config.slots.strong, config.slots.vision]
  return config.providers.filter((p) => ids.includes(p.id))
}

function list(names: string[]): string {
  return new Intl.ListFormat(locale.tag, { type: 'conjunction' }).format(names)
}

/** The first sentences of Privacy, only what is true of this state. */
export function privacyLead(s: ModelState): string[] {
  if (s.web) return [t('settings.privacy.lead.web'), t('settings.privacy.lead.us')]
  if (!s.config) return [t(s.ready ? 'settings.privacy.lead.unknown' : 'settings.home.loading'), t('settings.privacy.lead.us')]
  const to = destinations(s.config)
  if (to.length === 0) return [t('settings.privacy.lead.none'), t('settings.privacy.lead.us')]
  const names = list(to.map((p) => p.label))
  // The host accepts Ollama on this computer only; every other kind may send further.
  const here = to.every((p) => p.kind === 'ollama')
  return [t(here ? 'settings.privacy.lead.here' : 'settings.privacy.lead.to', { names }), t('settings.privacy.lead.us')]
}

export function modelNow(s: ModelState): string {
  if (s.web) return t('settings.privacy.model.web')
  if (!s.config) return ''
  const to = destinations(s.config)
  return to.length ? t('settings.privacy.now', { names: list(to.map((p) => p.label)) }) : t('settings.privacy.model.none')
}

export function bucketNow(status: SyncStatus | null): string {
  if (!status) return ''
  if (status.state === 'off') return t('settings.privacy.bucket.off')
  return t(status.state === 'paused_restore' ? 'settings.privacy.bucket.paused' : 'settings.privacy.bucket.on')
}

// ------------------------------------------------------------------ the narrow list

export function appearanceLine(theme: Theme, language: Language, mode: StudyMode): string {
  return [t(`settings.theme.${theme}`), LANGUAGE_NAMES[language], t(`settings.mode.${mode}`)].join(' · ')
}

export interface DataState {
  web: boolean
  /** Set when saving or reading the learner's data failed. */
  problem: string | null
  inventory: Inventory | null
  sync: SyncStatus | null
  syncConfig: SyncConfig | null
  syncFailed: boolean
  now: number
}

function syncWords(s: DataState): string | null {
  if (s.web) return t('settings.data.statusBrowser')
  if (s.syncFailed) return t('settings.home.syncFailed')
  const status = s.sync
  if (!status) return null
  if (status.state === 'off') return t('settings.home.syncOff')
  const last = status.last_synced_utc
  if (status.state !== 'idle' || last === null || status.stopped.length > 0) return statusView(status, s.syncConfig, s.now).title
  const then = new Date(last)
  const now = new Date(s.now)
  if (s.now - last < 60_000) return t('settings.home.syncedNow')
  const when = relativeTime(then, now)
  return t(then.toDateString() === now.toDateString() ? 'settings.home.syncedAgo' : 'settings.home.syncedOn', { when })
}

export function dataHomeLine(s: DataState): string {
  if (s.problem) return s.problem
  const topics = s.inventory ? tn('settings.home.topics', s.inventory.threads) : null
  return [syncWords(s), topics].filter(Boolean).join(' · ') || t('settings.home.loading')
}

export function aboutLine(version: string, web: boolean, updatesOn: boolean | null): string {
  const v = t('settings.about.short', { version })
  if (web) return `${v} · ${t('settings.home.demo')}`
  if (updatesOn === null) return v
  return `${v} · ${t(updatesOn ? 'settings.home.updatesOn' : 'settings.home.updatesOff')}`
}
