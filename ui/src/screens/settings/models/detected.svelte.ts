// "Detected on this computer": what the four cards say and what their buttons do. Saving,
// testing and removing a new provider is ConnectFlow's work, one flow per card, so each card
// has its own state. A provider that is already there is only switched to or tested again,
// never saved a second time.
import { reasonOf, type DetectedLocal, type ProviderView, type TutorPort } from '../../../lib/bridge/tutor'
import { ConnectFlow } from '../../start/connect.svelte'
import { destinationOf } from '../provider-form'

export const CARD_KINDS = ['claude_cli', 'codex_cli', 'gemini_cli', 'ollama'] as const
export type CardKind = (typeof CARD_KINDS)[number]
/** `unknown`: detection failed, so nothing is claimed about the program. */
export type CardStatus = 'looking' | 'unknown' | 'ready' | 'signIn' | 'missing' | 'broken'
export type CardAction = 'connect' | 'use' | 'active' | 'signIn' | 'none'

export interface Card {
  kind: CardKind
  status: CardStatus
  action: CardAction
  /** The provider this card stands for, if one is connected. */
  profile: ProviderView | null
  /** That provider answers in the chat. */
  active: boolean
  /** Ollama's endpoint and models; empty for a CLI. */
  endpoint: string
  models: string[]
}

export interface CardsInput {
  detected: DetectedLocal | null
  looking: boolean
  providers: readonly ProviderView[]
  activeId: string | null
  signedOut: (p: ProviderView) => boolean
  /** Where Ollama listens when detection did not find it. */
  ollamaDefault: string
}

export function cardsOf(s: CardsInput): Card[] {
  return CARD_KINDS.map((kind) => {
    const endpoint = kind === 'ollama' ? (s.detected?.ollama?.endpoint ?? s.ollamaDefault) : ''
    const matches = s.providers.filter(
      (p) => p.kind === kind && (kind !== 'ollama' || destinationOf(p.endpoint) === destinationOf(endpoint)),
    )
    const profile = matches.find((p) => p.id === s.activeId) ?? matches[0] ?? null
    const active = !!profile && profile.id === s.activeId
    const models = kind === 'ollama' ? (s.detected?.ollama?.models ?? []) : []

    let status: CardStatus
    if (!s.detected) status = s.looking ? 'looking' : 'unknown'
    else if (kind === 'ollama') status = s.detected.ollama ? 'ready' : 'missing'
    else {
      const cli = s.detected.clis.find((c) => c.kind === kind)
      status = !cli?.path ? 'missing' : cli.version_ok ? 'ready' : 'broken'
    }
    const usable = status === 'ready' || status === 'unknown'
    if (usable && profile && s.signedOut(profile)) status = 'signIn'

    let action: CardAction = 'none'
    if (status === 'signIn') action = 'signIn'
    else if (active) action = 'active'
    else if (profile) action = usable ? 'use' : 'none'
    else if (status === 'ready' && (kind !== 'ollama' || models.length > 0)) action = 'connect'
    return { kind, status, action, profile, active, endpoint, models }
  })
}

export interface DetectedDeps {
  port(): TutorPort | null
  refresh(): Promise<unknown>
  config: ConstructorParameters<typeof ConnectFlow>[1]
  tested(id: string, code: string): void
  /** Throws a PortError when the host refuses. */
  setActive(id: string): Promise<void>
}

export class DetectedCards {
  detected: DetectedLocal | null = $state.raw(null)
  looking = $state(false)
  failed = $state(false)
  /** The Ollama model the learner picked. */
  choice = $state('')
  readonly flows: Record<CardKind, ConnectFlow>
  #checking: Partial<Record<CardKind, boolean>> = $state({})
  #problems: Partial<Record<CardKind, string>> = $state({})
  #deps: DetectedDeps

  constructor(deps: DetectedDeps) {
    this.#deps = deps
    const flow = () => new ConnectFlow(deps.port, deps.config, deps.tested, { activate: true })
    this.flows = { claude_cli: flow(), codex_cli: flow(), gemini_cli: flow(), ollama: flow() }
  }

  /** Looks again; what was found before stays on screen meanwhile. */
  async detect(): Promise<void> {
    if (this.looking) return
    this.looking = true
    this.failed = false
    try {
      const port = this.#deps.port()
      if (!port) throw new Error('no tutor')
      this.detected = await port.detectLocal()
      this.#problems = {}
      // An error of before no longer describes what was found now; a sign-in still waits.
      for (const flow of Object.values(this.flows)) if (flow.connection.state === 'error') flow.reset()
    } catch {
      this.failed = true
    } finally {
      this.looking = false
    }
  }

  model(card: Card): string {
    return card.models.includes(this.choice) ? this.choice : (card.models[0] ?? '')
  }

  busy(kind: CardKind): boolean {
    return this.flows[kind].connection.state === 'connecting' || !!this.#checking[kind]
  }

  problem(kind: CardKind): string | null {
    const c = this.flows[kind].connection
    return c.state === 'error' ? c.code : (this.#problems[kind] ?? null)
  }

  /** "Connect & Use". True when the provider now answers. */
  async connect(card: Card): Promise<boolean> {
    if (card.profile || this.busy(card.kind)) return false
    const flow = this.flows[card.kind]
    // An outcome or sign-in of a provider that is gone does not block a new connection.
    flow.reset()
    delete this.#problems[card.kind]
    await flow.connect({ kind: card.kind, endpoint: card.endpoint, models: card.models }, this.model(card))
    return flow.connection.state === 'done'
  }

  /** "Use" on a connected provider. */
  async use(card: Card): Promise<boolean> {
    if (!card.profile || this.busy(card.kind)) return false
    delete this.#problems[card.kind]
    this.flows[card.kind].reset()
    try {
      await this.#deps.setActive(card.profile.id)
      return true
    } catch (e) {
      this.#problems[card.kind] = reasonOf(e)
      return false
    }
  }

  /** "Check again" after signing in. True when the test passed. */
  async recheck(card: Card): Promise<boolean> {
    const { kind, profile } = card
    if (!profile || this.busy(kind)) return false
    delete this.#problems[kind]
    const flow = this.flows[kind]
    const c = flow.connection
    if (c.state === 'signIn' && c.providerId === profile.id) {
      // This card started the connection: the flow finishes it and makes it active.
      await flow.recheck()
      const after: string = flow.connection.state
      if (after === 'signIn') this.#problems[kind] = 'cli_not_authenticated'
      return after === 'done'
    }
    const port = this.#deps.port()
    if (!port) {
      this.#problems[kind] = 'unavailable'
      return false
    }
    this.#checking[kind] = true
    let code: string
    try {
      code = (await port.test({ id: profile.id })).code
    } catch (e) {
      code = reasonOf(e)
    }
    this.#deps.tested(profile.id, code)
    await this.#deps.refresh()
    delete this.#checking[kind]
    if (code !== 'ok') this.#problems[kind] = code
    return code === 'ok'
  }
}
