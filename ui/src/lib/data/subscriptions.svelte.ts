// What the connected programs say about their subscriptions (D-130): plan, models and how much of
// the limits is left. Asked when the learner is about to see it, never in the background, and kept
// for this window only.
import type { ProgramSubscription, ProviderKind, SubscriptionLimit, TutorPort } from '../bridge/tutor'
import { formatDate, formatNumber, t } from '../i18n'
import { modelName } from './model-name'
import { tutor } from './tutor.svelte'

/** An answer younger than this is shown as it is. */
export const FRESH_MS = 60_000

export class Subscriptions {
  list: readonly ProgramSubscription[] = $state.raw([])
  #asked = -Infinity
  #running: Promise<void> | null = null

  constructor(private deps: { port(): Pick<TutorPort, 'subscriptions'> | null; now(): number }) {}

  /**
   * Reads them again unless they are fresh. What was known stays on screen meanwhile. `force`:
   * bypasses the freshness window (e.g. another program connected or a request just hit a limit),
   * so no earlier answer (nor one on its way) will do.
   */
  refresh(force = false): Promise<void> {
    if (this.#running) return force ? this.#running.then(() => this.refresh(true)) : this.#running
    if (!force && this.deps.now() - this.#asked < FRESH_MS) return Promise.resolve()
    this.#asked = this.deps.now()
    this.#running = this.#read().finally(() => (this.#running = null))
    return this.#running
  }

  async #read() {
    try {
      const next = await this.deps.port()?.subscriptions()
      // A program that did not answer this time keeps what it said before.
      if (next) this.list = next.map((n) => (n.plan || n.models.length || n.limits.length ? n : (this.of(n.kind) ?? n)))
    } catch {
      // Nothing is claimed about a subscription that could not be read.
    }
  }

  of(kind: ProviderKind): ProgramSubscription | undefined {
    return this.list.find((s) => s.kind === kind)
  }

  /** The program's own name for a model whose ID says too little ("opus" is "Opus 5.6"). */
  modelName(kind: ProviderKind, id: string): string | undefined {
    const name = this.of(kind)?.models.find((m) => m.id === id)?.name
    const own = modelName(id)
    // A longer name of the same family, or any name for an ID that has none.
    return name && (own === id || name.startsWith(own + ' ')) ? name : undefined
  }
}

const cap = (word: string) => word.charAt(0).toUpperCase() + word.slice(1)

/** "Claude Max", "ChatGPT Plus"; null while the plan is not known. */
export function planText(kind: ProviderKind, plan: string | null | undefined): string | null {
  if (!plan || plan === 'chatgpt') return null
  if (plan === 'api_key') return t('tutor.plan.payg')
  const name = plan.split(/[_-]/).filter(Boolean).map(cap).join(' ')
  const makers: Partial<Record<ProviderKind, string>> = { claude_cli: 'Claude', codex_cli: 'ChatGPT', opencode_cli: 'OpenCode' }
  return makers[kind] ? `${makers[kind]} ${name}` : null
}

export interface LimitText {
  /** "5 hours", "1 week". */
  window: string
  left: number
  /** "84% left", or until when it is used up. */
  state: string
  /** When it starts anew; empty when `state` says it. */
  resets: string
  out: boolean
}

const UNITS = [['week', 10_080], ['day', 1440], ['hour', 60], ['minute', 1]] as const

export function limitText(limit: SubscriptionLimit, now: number): LimitText {
  const [unit, size] = UNITS.find(([, size]) => limit.minutes % size === 0) ?? UNITS[3]
  const window = formatNumber(limit.minutes / size, { style: 'unit', unit, unitDisplay: 'long' })
  const end = limit.resets_utc === null ? null : limit.resets_utc * 1000
  // The window ended since it was read: the next one is empty.
  const left = end !== null && end <= now ? 100 : 100 - limit.used
  const time = end !== null && end > now ? timeText(end, now) : ''
  const out = left <= 0
  const percent = formatNumber(left / 100, { style: 'percent' })
  return {
    window,
    left,
    state: out ? (time ? t('tutor.limit.until', { time }) : t('tutor.limit.out')) : t('tutor.limit.left', { percent }),
    resets: out || !time ? '' : t('tutor.limit.resets', { time }),
    out,
  }
}

/**
 * When every used-up window (`used >= 100`) has opened again, in ms since the epoch.
 * Null when none is used up (or all have already passed), or when any used-up window has no reset time.
 */
export function limitReset(limits: readonly SubscriptionLimit[], now: number): number | null {
  let latest: number | null = null
  for (const limit of limits) {
    if (limit.used < 100) continue
    if (limit.resets_utc === null) return null
    const end = limit.resets_utc * 1000
    if (end <= now) continue
    if (latest === null || end > latest) latest = end
  }
  return latest
}

/** The hour within a day, with its date after that. */
export function timeText(at: number, now: number): string {
  const hour = { hour: 'numeric', minute: '2-digit' } as const
  return formatDate(at, at - now < 86_400_000 ? hour : { day: 'numeric', month: 'short', ...hour })
}

export const subscriptions = new Subscriptions({ port: () => tutor.port, now: () => Date.now() })
