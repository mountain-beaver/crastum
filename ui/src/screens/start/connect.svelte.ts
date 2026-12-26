// One-click model connection on Start: turns the host's local detection into the offers the card
// shows, then saves, tests and (when a test fails for good) removes the provider while reporting
// its state. After the card is gone a started connection still finishes and the settings are read
// again (the sidebar shows them); only the card's own state stays as it was.
// Settings uses one flow per detected card with `activate`, so the connected provider also
// answers in the chat when others exist already.
import { reasonOf, type DetectedLocal, type ProviderKind, type TutorConfig, type TutorPort } from '../../lib/bridge/tutor'
import { kindName } from '../../lib/data/tutor-text'

export interface Offer {
  kind: ProviderKind
  /** Ollama's endpoint; empty for a CLI (the host finds the program). */
  endpoint: string
  /** The models of Ollama and OpenCode, one of which has to be chosen; empty for the others. */
  models: string[]
}

/** CLIs offered on Start, in the order the card shows them. custom_cli is never offered here. */
const CLI_KINDS: ProviderKind[] = ['claude_cli', 'codex_cli', 'gemini_cli', 'opencode_cli']

/** The local offers of one detection reply: usable CLIs first, then Ollama when it answered. */
export function offersOf(detected: DetectedLocal | null): Offer[] {
  if (!detected) return []
  const out: Offer[] = []
  for (const kind of CLI_KINDS) {
    const cli = detected.clis.find((c) => c.kind === kind)
    const models = cli?.models ?? []
    // OpenCode without a model of a signed-in service has nothing to connect.
    if (kind === 'opencode_cli' && models.length === 0) continue
    if (cli?.path && cli.version_ok) out.push({ kind, endpoint: '', models })
  }
  if (detected.ollama) {
    out.push({ kind: 'ollama', endpoint: detected.ollama.endpoint, models: [...detected.ollama.models] })
  }
  return out
}

export type DetectionState =
  | { state: 'idle' }
  | { state: 'looking' }
  | { state: 'found'; offers: Offer[] }
  | { state: 'none' }
  | { state: 'failed' }

export type ConnectionState =
  | { state: 'idle' }
  | { state: 'connecting'; kind: ProviderKind }
  | { state: 'signIn'; kind: ProviderKind; command: string; providerId: string }
  | { state: 'error'; code: string }
  | { state: 'done'; label: string }

export class ConnectFlow {
  detection: DetectionState = $state({ state: 'idle' })
  connection: ConnectionState = $state({ state: 'idle' })
  #port: () => TutorPort | null
  #refresh: () => Promise<TutorConfig | null>
  #tested: (id: string, code: string) => void
  /** Make the provider active after a passed test (Settings); Start leaves the slots to the host. */
  #activate: boolean
  /** Bumped by dispose(): late replies then do not move the state. */
  #epoch = 0

  constructor(
    port: () => TutorPort | null,
    refresh: () => Promise<TutorConfig | null>,
    tested: (id: string, code: string) => void = () => {},
    options: { activate?: boolean } = {},
  ) {
    this.#port = port
    this.#refresh = refresh
    this.#tested = tested
    this.#activate = options.activate ?? false
  }

  /** Start shows the card again: an outcome of an earlier visit is over, a running test goes on. */
  reopen() {
    if (this.connection.state === 'done' || this.connection.state === 'error') this.connection = { state: 'idle' }
  }

  /** Forgets a sign-in that no longer applies (its provider was removed or has passed since). */
  reset() {
    if (this.connection.state !== 'connecting') this.connection = { state: 'idle' }
  }

  /** The card was dismissed: replies still on their way do not move its state. */
  dispose() {
    this.#epoch++
  }

  /** Looks for local CLIs and a running Ollama. Runs again for "Check again". */
  async detect(): Promise<void> {
    if (this.detection.state === 'looking') return
    const epoch = this.#epoch
    this.detection = { state: 'looking' }
    const port = this.#port()
    if (!port) {
      this.detection = { state: 'failed' }
      return
    }
    try {
      const detected = await port.detectLocal()
      if (epoch !== this.#epoch) return
      const offers = offersOf(detected)
      this.detection = offers.length ? { state: 'found', offers } : { state: 'none' }
    } catch {
      if (epoch !== this.#epoch) return
      this.detection = { state: 'failed' }
    }
  }

  /** Saves one provider, tests it and reports the outcome in the card. Never two at once. */
  async connect(offer: Offer, model?: string): Promise<void> {
    const state = this.connection.state
    if (state === 'connecting' || state === 'signIn' || state === 'done') return
    const epoch = this.#epoch
    const port = this.#port()
    if (!port) {
      this.connection = { state: 'error', code: 'unavailable' }
      return
    }
    this.connection = { state: 'connecting', kind: offer.kind }
    const id = `p-${Date.now().toString(36)}`
    const label = kindName(offer.kind)
    try {
      await port.providerSave({
        id,
        kind: offer.kind,
        label,
        endpoint: offer.endpoint,
        model: offer.models.length > 0 ? (model ?? offer.models[0]) : '',
      })
    } catch (e) {
      if (epoch !== this.#epoch) return
      this.connection = { state: 'error', code: reasonOf(e) }
      return
    }
    await this.#testAndReport(port, epoch, { id, kind: offer.kind, label })
  }

  /** Tests the provider saved for sign-in again (after the learner ran the command). */
  async recheck(): Promise<void> {
    const current = this.connection
    if (current.state !== 'signIn') return
    const epoch = this.#epoch
    const port = this.#port()
    if (!port) {
      this.connection = { state: 'error', code: 'unavailable' }
      return
    }
    this.connection = { state: 'connecting', kind: current.kind }
    await this.#testAndReport(port, epoch, {
      id: current.providerId,
      kind: current.kind,
      label: kindName(current.kind),
    })
  }

  async #testAndReport(
    port: TutorPort,
    epoch: number,
    target: { id: string; kind: ProviderKind; label: string },
  ): Promise<void> {
    let code: string
    try {
      code = (await port.test({ id: target.id })).code
    } catch (e) {
      code = reasonOf(e)
    }
    this.#tested(target.id, code)
    if (code === 'ok') {
      let refused: string | null = null
      if (this.#activate) {
        try {
          await port.activeSet({ provider_id: target.id })
        } catch (e) {
          // The provider works and stays; only the switch to it failed.
          refused = reasonOf(e)
        }
      }
      await this.#config()
      if (epoch !== this.#epoch) return
      this.connection = refused === null ? { state: 'done', label: target.label } : { state: 'error', code: refused }
      return
    }
    if (code === 'cli_not_authenticated') {
      const config = await this.#config()
      if (epoch !== this.#epoch) return
      const command = config?.kinds.find((k) => k.kind === target.kind)?.sign_in ?? ''
      this.connection = { state: 'signIn', kind: target.kind, command, providerId: target.id }
      return
    }
    // The provider cannot work later: remove it so the card stays ready to try another.
    try {
      await port.providerRemove({ id: target.id, undo: true })
    } catch {
      // Removing an already gone provider still ends in the same error line.
    }
    await this.#config()
    if (epoch !== this.#epoch) return
    this.connection = { state: 'error', code }
  }

  async #config(): Promise<TutorConfig | null> {
    try {
      return await this.#refresh()
    } catch {
      return null
    }
  }
}
