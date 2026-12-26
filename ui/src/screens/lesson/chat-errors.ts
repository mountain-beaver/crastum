// The plan behind ChatError: tone, whether to show the sign-in command, and the one to three
// actions that help. Pure so every reason code can be checked without mounting the card.
import type { ProviderKind, ProviderView } from '../../lib/bridge/tutor'
import { programName } from '../../lib/data/model-name'
import { timeText } from '../../lib/data/subscriptions.svelte'
import { kindName, TUTOR_REASONS } from '../../lib/data/tutor-text'
import { t } from '../../lib/i18n'
import type { ChatTurn } from './state.svelte'

export type ErrorAction = 'retry' | 'switch' | 'models' | 'skills' | 'guided' | 'finish' | 'review' | 'offline'
export type ErrorTone = 'quiet' | 'warning' | 'danger'

export interface ErrorPlanOptions {
  canSwitch?: boolean
  canOffline?: boolean
  command?: string | null
}

export interface ErrorPlan {
  tone: ErrorTone
  /** First action is the most useful one (primary look). */
  actions: ErrorAction[]
  /** The active CLI has a sign-in command to show as text. */
  command: boolean
}

const RATE = new Set(['http_rate_limited', 'cli_rate_limited'])
const AUTH_CLI = new Set(['cli_not_authenticated', 'not_signed_in'])
const SETTINGS = new Set([
  'http_unauthorized',
  'missing_key',
  'http_not_found',
  'cli_not_installed',
  'cli_bad_args',
  'not_installed',
])
const DAY = 86_400_000
const BLOCKED = new Set(['blocked_mode_tutor', 'blocked_mode_hints', 'blocked_assessment'])
const KNOWN: readonly string[] = TUTOR_REASONS

export function errorPlan(code: string, opts: ErrorPlanOptions = {}): ErrorPlan {
  const { canSwitch = false, canOffline = false, command = null } = opts

  // A stopped or unanswered request is not a failure: quiet tone, only Retry.
  if (code === 'cancelled' || code === 'unanswered' || code === 'closed') {
    return { tone: 'quiet', actions: ['retry'], command: false }
  }

  let tone: ErrorTone = 'warning'
  let wantsCommand = false
  let base: ErrorAction[]

  if (RATE.has(code)) {
    // Waiting may help, but the other model is faster than retrying the limited one.
    base = canSwitch ? ['switch', 'retry'] : ['retry']
  } else if (code === 'cli_model_unavailable') {
    // The model itself no longer answers: the picker also lists other models of this program.
    tone = 'danger'
    base = ['switch', 'models']
  } else if (AUTH_CLI.has(code)) {
    // The learner signs in with the program itself, then retries the same request.
    tone = 'danger'
    wantsCommand = typeof command === 'string' && command.trim().length > 0
    base = ['retry', 'models']
  } else if (SETTINGS.has(code) || code.startsWith('destination_')) {
    // Wrong key, endpoint, model or program: settings come first, retry only after a fix.
    tone = 'danger'
    base = ['models']
    if (canSwitch || code === 'http_not_found') base.push('switch')
    base.push('retry')
  } else if (code === 'needs_model') {
    tone = 'danger'
    base = ['models']
  } else if (code === 'skill_off') {
    base = ['skills']
  } else if (code === 'blocked_mode_tutor') {
    base = ['guided', 'finish']
  } else if (code === 'blocked_mode_hints') {
    base = ['guided']
  } else if (code === 'blocked_assessment') {
    base = ['review']
  } else if (code === 'refused') {
    base = canSwitch ? ['retry', 'switch'] : ['retry']
  } else {
    // Network, timeouts, server errors, malformed replies and the rest: retry, or another model.
    base = canSwitch ? ['retry', 'switch'] : ['retry']
    if (!KNOWN.includes(code)) tone = 'danger'
  }

  const actions: ErrorAction[] = []
  for (const action of base) {
    if (actions.length < 3 && !actions.includes(action)) actions.push(action)
  }
  // Offline is a fallback at the end when the topic works without a model; blocked modes
  // cannot go offline at all.
  const blocked = BLOCKED.has(code)
  if (canOffline && !blocked && actions.length < 3 && !actions.includes('offline')) {
    actions.push('offline')
  }

  return { tone, actions, command: wantsCommand }
}

/**
 * The subscription CLI (no own key) that hit its rate limit for this turn, or null when the card
 * must not show a reset time (HTTP provider, own API key, or a turn that does not say who was asked).
 */
export function rateLimitProvider(
  chat: Pick<ChatTurn, 'summary' | 'provider' | 'providerHasKey'> | undefined,
  providers: readonly Pick<ProviderView, 'kind' | 'label' | 'has_key'>[] | undefined,
): ProviderKind | null {
  if (chat?.provider) return chat.provider.endsWith('_cli') && !chat.providerHasKey ? chat.provider : null
  const recorded = chat?.summary?.provider
  if (!recorded?.endsWith('_cli')) return null
  // A stored turn names its profile by kind and label only; when that fits one with a key too, nothing is said.
  const same = providers?.filter((p) => p.kind === recorded) ?? []
  const named = same.filter((p) => p.label === chat?.summary?.provider_label)
  return (named.length ? named : same).some((p) => p.has_key) ? null : recorded
}

/**
 * The card's sentence when a CLI subscription hit its limit and a future reset time is known.
 * Null when `code` is not `cli_rate_limited`, no program is given, or the reset time is absent/past.
 */
export function rateLimitLine(
  code: string,
  kind: ProviderKind | null | undefined,
  resetAt: number | null | undefined,
  now: number,
): string | null {
  if (code !== 'cli_rate_limited' || !kind || resetAt == null || resetAt <= now) return null
  const words = { program: programName(kindName(kind)), time: timeText(resetAt, now) }
  // "At" an hour, but "on" a date: `timeText` adds the date after a day.
  return resetAt - now < DAY ? t('lesson.error.rateLimitUntil', words) : t('lesson.error.rateLimitUntilDate', words)
}

/** Calls `onPass` once `at` (epoch ms) arrives; returns a cleanup that cancels the timer. */
export function afterReset(at: number | null | undefined, onPass: () => void): () => void {
  if (at == null || at <= Date.now()) return () => undefined
  let id: ReturnType<typeof setTimeout> | undefined
  const arm = () => {
    const left = at - Date.now()
    if (left <= 0) {
      id = undefined
      onPass()
      return
    }
    id = setTimeout(arm, Math.min(left, 0x7fffffff))
  }
  arm()
  return () => {
    if (id !== undefined) clearTimeout(id)
  }
}
