// Settings > AI & Tutor: what the learner is told and which rows the list holds. One row per
// maker, a custom provider has a row of its own. Facts in, facts out: no store, no words.
import type { ProviderKind, ProviderView, SlotsView } from '../../../lib/bridge/tutor'
import type { ModelStatus } from '../../../lib/data/tutor.svelte'
import type { Card, CardKind } from './detected.svelte'
import type { PresetId } from './presets'

export type MakerId = 'claude' | 'openai' | 'gemini' | 'opencode' | 'ollama' | 'openrouter' | 'other'
/** A maker, or the own row of one custom provider. */
export type RowKey = MakerId | `own:${string}`

export const MAKERS: readonly MakerId[] = ['claude', 'openai', 'gemini', 'opencode', 'ollama', 'openrouter', 'other']
/** Proper names: the same in every language. */
export const MAKER_NAMES: Record<Exclude<MakerId, 'other'>, string> = {
  claude: 'Claude',
  openai: 'OpenAI',
  gemini: 'Gemini',
  opencode: 'OpenCode',
  ollama: 'Ollama',
  openrouter: 'OpenRouter',
}
/** The program on this computer that is one way to a maker. */
export const LOCAL_KIND: Partial<Record<MakerId, CardKind>> = { claude: 'claude_cli', openai: 'codex_cli', gemini: 'gemini_cli', opencode: 'opencode_cli', ollama: 'ollama' }
/** The ways that open the provider form. */
export const PRESETS_OF: Record<MakerId, readonly PresetId[]> = {
  claude: ['anthropic'],
  openai: ['openai'],
  gemini: ['gemini'],
  // Its keys are entered in the program itself.
  opencode: [],
  ollama: ['ollama'],
  openrouter: ['openrouter'],
  other: ['compatible', 'cli'],
}

const HOSTS: Record<string, MakerId> = {
  'api.anthropic.com': 'claude',
  'api.openai.com': 'openai',
  'generativelanguage.googleapis.com': 'gemini',
  'openrouter.ai': 'openrouter',
}
const KINDS: Partial<Record<ProviderKind, MakerId>> = { claude_cli: 'claude', codex_cli: 'openai', gemini_cli: 'gemini', opencode_cli: 'opencode', ollama: 'ollama' }

function hostOf(endpoint: string): string {
  try {
    return new URL(endpoint).hostname.toLowerCase()
  } catch {
    return ''
  }
}

/** The known service behind a provider, by kind and address; null for the learner's own. */
export function serviceOf(kind: ProviderKind, endpoint = ''): MakerId | null {
  const byKind = KINDS[kind]
  if (byKind) return byKind
  if (kind === 'custom_cli') return null
  const host = hostOf(endpoint)
  if (host) return HOSTS[host] ?? null
  // No address to go by: the Anthropic protocol is Anthropic's.
  return kind === 'anthropic' ? 'claude' : null
}

export function rowKeyOf(p: ProviderView): RowKey {
  return serviceOf(p.kind, p.endpoint) ?? `own:${p.id}`
}

export function makerOfCard(kind: CardKind): MakerId {
  return KINDS[kind]!
}

export type StatusOf = (p: ProviderView) => ModelStatus

export type RowState = 'add' | 'install' | 'found' | 'ready' | 'connected' | 'signIn' | 'noKey' | 'broken'

/** The quiet word of a row. Null: nothing is claimed (detection has not said yet). */
export function rowState(maker: MakerId | null, providers: readonly ProviderView[], card: Card | null, statusOf: StatusOf): RowState | null {
  if (providers.length) {
    const all = providers.map(statusOf)
    if (all.includes('ready')) return 'connected'
    if (all.includes('signIn')) return 'signIn'
    return all.includes('attention') ? 'noKey' : 'broken'
  }
  if (card?.status === 'ready') return maker === 'ollama' && card.models.length > 0 ? 'ready' : 'found'
  if (card?.status === 'broken') return 'broken'
  if (maker !== 'ollama') return 'add'
  return card?.status === 'missing' ? 'install' : null
}

export interface Row {
  key: RowKey
  /** Null: a custom provider. */
  maker: MakerId | null
  providers: ProviderView[]
  /** The program of this maker on this computer. */
  card: Card | null
  state: RowState | null
}

export interface RowsInput {
  providers: readonly ProviderView[]
  cards: readonly Card[]
  statusOf: StatusOf
}

/** Every row, in the fixed order: known makers, the learner's own, then "Something else". */
export function rowsOf({ providers, cards, statusOf }: RowsInput): Row[] {
  const row = (key: RowKey, maker: MakerId | null): Row => {
    const mine = providers.filter((p) => rowKeyOf(p) === key)
    const card = (maker && cards.find((c) => c.kind === LOCAL_KIND[maker])) || null
    return { key, maker, providers: mine, card, state: maker === 'other' ? 'add' : rowState(maker, mine, card, statusOf) }
  }
  const own = providers.filter((p) => serviceOf(p.kind, p.endpoint) === null)
  return [
    ...MAKERS.filter((m) => m !== 'other').map((m) => row(m, m)),
    ...own.map((p) => row(`own:${p.id}`, null)),
    row('other', 'other'),
  ]
}

export type PhraseState = 'web' | 'reading' | 'unreadable' | 'answering' | 'noKey' | 'signIn' | 'failed' | 'ready' | 'looking' | 'offline'

export interface Phrase {
  state: PhraseState
  /** The row the phrase speaks for: it is not repeated in the list. */
  row: RowKey | null
  /** The connected provider it speaks of. */
  provider: ProviderView | null
  /** The program it speaks of; without `provider`, its next step is the step of the phrase. */
  card: Card | null
}

export interface PhraseInput {
  web: boolean
  /** Reading the settings has ended. */
  read: boolean
  /** Null until the settings are read, and when they cannot be. */
  providers: readonly ProviderView[] | null
  activeId: string | null
  statusOf: StatusOf
  cards: readonly Card[]
  /** Detection has not answered yet. */
  looking: boolean
  /** Why the last step of a program failed. */
  problem: (kind: CardKind) => string | null
}

const OF_STATUS: Record<Exclude<ModelStatus, 'local'>, PhraseState> = { ready: 'answering', attention: 'noKey', signIn: 'signIn', failed: 'failed' }

const bare = (state: PhraseState): Phrase => ({ state, row: null, provider: null, card: null })

export function phraseOf(s: PhraseInput): Phrase {
  if (s.web) return bare('web')
  if (!s.providers) return bare(s.read ? 'unreadable' : 'reading')
  const of = (state: PhraseState, provider: ProviderView): Phrase => ({
    state,
    row: rowKeyOf(provider),
    provider,
    card: s.cards.find((c) => c.profile?.id === provider.id) ?? null,
  })
  const found = (state: PhraseState, card: Card): Phrase => ({ state, row: makerOfCard(card.kind), provider: null, card })

  const active = s.providers.find((p) => p.id === s.activeId)
  if (active) {
    const status = s.statusOf(active)
    return of(status === 'local' ? 'answering' : OF_STATUS[status], active)
  }
  // Nothing answers: a sign-in that waits comes first, then what one press would connect.
  const waiting = s.cards.find((c) => c.action === 'signIn')
  if (waiting) return found('signIn', waiting)
  const usable = s.providers.find((p) => s.statusOf(p) === 'ready')
  if (usable) return of('ready', usable)
  const next = s.cards.find((c) => c.action === 'connect')
  if (next) return found(s.problem(next.kind) ? 'failed' : 'ready', next)
  const [first] = s.providers
  if (first) {
    const status = s.statusOf(first)
    return of(status === 'local' ? 'ready' : status === 'ready' ? 'ready' : OF_STATUS[status], first)
  }
  return bare(s.looking ? 'looking' : 'offline')
}

/**
 * The program whose next step is the step of the phrase: its controls stand there and nowhere
 * else. With a connected provider only a waiting sign-in is the program's to solve.
 */
export function stepOf({ card, provider, state }: Phrase): Card | null {
  return card && (!provider || (state === 'signIn' && card.action === 'signIn')) ? card : null
}

/**
 * "Switch to offline": frees the chat slot and every slot that held the same provider. Another
 * provider the learner put in a slot stays there.
 */
export function offlinePatch(slots: SlotsView): Partial<SlotsView> {
  const id = slots.cheap
  return { cheap: null, ...(id && slots.strong === id && { strong: null }), ...(id && slots.vision === id && { vision: null }) }
}

/** The providers other jobs still go to while nothing answers in the chat. */
export function stillBound(slots: SlotsView): string[] {
  if (slots.cheap) return []
  return [...new Set([slots.strong, slots.vision].filter((id): id is string => !!id))]
}
