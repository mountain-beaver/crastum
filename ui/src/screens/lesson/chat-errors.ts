// The plan behind ChatError: tone, whether to show the sign-in command, and the one to three
// actions that help. Pure so every reason code can be checked without mounting the card.
import { TUTOR_REASONS } from '../../lib/data/tutor-text'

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
  } else if (AUTH_CLI.has(code)) {
    // The learner signs in with the program itself, then retries the same request.
    tone = 'danger'
    wantsCommand = typeof command === 'string' && command.trim().length > 0
    base = ['retry', 'models']
  } else if (SETTINGS.has(code) || code.startsWith('destination_')) {
    // Wrong key, endpoint, model or program: settings come first, retry only after a fix.
    tone = 'danger'
    base = ['models']
    if (canSwitch) base.push('switch')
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
  } else if (code.startsWith('consent_')) {
    // Nothing was sent; a fresh request asks for approval again.
    base = ['retry']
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
