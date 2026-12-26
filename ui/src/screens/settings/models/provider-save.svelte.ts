// One opening of the provider sheet: the typed fields and "Save & Test" (save, then the key,
// then a test). A new provider that never passed is removed when the sheet closes, unless the
// learner keeps it. The key lives in this object only while the sheet is open: it is never put
// into an error, a message or the console.
import { reasonOf, type KindInfo, type ProviderKind, type ProviderSave, type ProviderView, type TutorPort } from '../../../lib/bridge/tutor'
import { TUTOR_REASONS } from '../../../lib/data/tutor-text'
import { keyWillClear } from '../provider-form'
import { rememberModels } from './catalogue.svelte'
import { hostFindsProgram, kindFor, shapeOf, type FormShape, type Preset } from './presets'

export type Step = 'save' | 'key' | 'test'
export type Field = 'label' | 'endpoint' | 'model' | 'key' | 'program'
export type SubmitResult = 'connected' | 'failed' | 'invalid' | 'ignored'

export interface Failure {
  step: Step
  code: string
  /** The host holds what was typed (the key aside): only a later step failed. */
  stored: boolean
}

export interface DraftHost {
  port(): TutorPort | null
  refresh(): Promise<unknown>
  tested(id: string, code: string, models?: string[]): void
  /** Save & Test failed after its sheet was closed, so nothing on screen says it. */
  unseen?(failure: Failure): void
}

export interface DraftInit {
  kind: ProviderKind
  shape: FormShape
  label: string
  endpoint: string
  model: string
  /** The provider being edited; absent while adding one. */
  provider?: ProviderView
}

/** A reason code the app has a line for; anything else from the host is not repeated. */
function codeOf(e: unknown): string {
  const code = reasonOf(e)
  return (TUTOR_REASONS as readonly string[]).includes(code) ? code : 'internal'
}

export class ProviderDraft {
  readonly id: string
  readonly kind: ProviderKind
  readonly shape: FormShape
  readonly adding: boolean
  label = $state('')
  endpoint = $state('')
  model = $state('')
  /** Arguments of a custom CLI, one per line. */
  args = $state('')
  key = $state('')
  /** What the host holds under this ID; null while nothing was saved. */
  saved: ProviderView | null = $state.raw(null)
  busy = $state(false)
  failure: Failure | null = $state.raw(null)
  invalid: Field | null = $state(null)
  #host: DraftHost
  #closed = false
  #kept = false
  #passed = false

  constructor(host: DraftHost, init: DraftInit) {
    this.#host = host
    this.adding = !init.provider
    this.id = init.provider?.id ?? `p-${Date.now().toString(36)}`
    this.kind = init.kind
    this.shape = init.shape
    this.label = init.label
    this.endpoint = init.endpoint
    this.model = init.model
    this.args = init.provider?.args?.join('\n') ?? ''
    this.saved = init.provider ?? null
  }

  /** The unsaved address or kind clears the saved key. */
  get keyClears(): boolean {
    return keyWillClear(this.saved, { kind: this.kind, endpoint: this.endpoint })
  }

  /** "Keep it anyway": a new provider is saved but did not connect. */
  get canKeep(): boolean {
    return this.adding && !this.busy && this.failure !== null && this.saved !== null
  }

  #missing(): Field | null {
    if (!this.label.trim()) return 'label'
    if (this.shape.program && !this.endpoint.trim()) return 'program'
    if (this.shape.endpoint && !this.endpoint.trim()) return 'endpoint'
    const keyHeld = !!this.saved?.has_key && !this.keyClears
    if (this.adding && this.shape.key === 'required' && !this.key.trim() && !keyHeld) return 'key'
    if (this.shape.modelRequired && !this.model.trim()) return 'model'
    return null
  }

  #request(): ProviderSave {
    const request: ProviderSave = {
      id: this.id,
      kind: this.kind,
      label: this.label.trim(),
      endpoint: hostFindsProgram(this.kind) ? '' : this.endpoint.trim(),
      model: this.model.trim(),
    }
    // Absent keeps the stored arguments.
    if (this.shape.program) request.args = this.args.split('\n').map((a) => a.trim()).filter(Boolean)
    return request
  }

  async submit(): Promise<SubmitResult> {
    if (this.busy || this.#closed || this.#passed) return 'ignored'
    this.invalid = this.#missing()
    this.failure = null
    if (this.invalid) return 'invalid'
    const port = this.#host.port()
    if (!port) {
      this.failure = { step: 'save', code: 'unavailable', stored: false }
      return 'failed'
    }
    this.busy = true
    const secret = this.key.trim()
    let step: Step = 'save'
    try {
      this.saved = await port.providerSave(this.#request())
      if (secret) {
        step = 'key'
        this.saved = await port.keySet({ id: this.id, key: secret })
        this.key = ''
      }
      step = 'test'
      const { code, models } = await port.test({ id: this.id })
      rememberModels(this.saved, code === 'ok' ? models : undefined)
      this.#host.tested(this.id, code)
      if (code !== 'ok') {
        this.failure = { step, code, stored: true }
        return 'failed'
      }
      this.#passed = true
      return 'connected'
    } catch (e) {
      const code = codeOf(e)
      if (step === 'test') this.#host.tested(this.id, code)
      this.failure = { step, code, stored: step !== 'save' }
      return 'failed'
    } finally {
      await this.#reread()
      this.busy = false
      // The sheet was closed while this ran.
      if (this.#closed) {
        const failure = this.failure
        await this.#discard()
        if (failure) this.#host.unseen?.(failure)
      }
    }
  }

  /** Keeps a new provider that did not connect. */
  keep(): boolean {
    if (!this.canKeep) return false
    this.#kept = true
    this.key = ''
    return true
  }

  /** The sheet is gone: forgets the typed key and removes a new provider that never connected. */
  async close(): Promise<void> {
    if (this.#closed) return
    this.#closed = true
    this.key = ''
    if (!this.busy) await this.#discard()
  }

  async clearKey(): Promise<boolean> {
    const port = this.#host.port()
    if (!port || this.busy || !this.saved) return false
    this.busy = true
    this.failure = null
    try {
      this.saved = await port.keyClear({ id: this.id })
      return true
    } catch (e) {
      this.failure = { step: 'key', code: codeOf(e), stored: false }
      return false
    } finally {
      await this.#reread()
      this.busy = false
    }
  }

  /** The host's own dialog picks the program of a custom CLI; its path is never typed. */
  async pickProgram(): Promise<void> {
    const port = this.#host.port()
    if (!port || this.busy) return
    try {
      const picked = await port.programPick()
      if (!picked) return
      this.endpoint = picked.path
      if (this.invalid === 'program') this.invalid = null
    } catch (e) {
      this.failure = { step: 'save', code: codeOf(e), stored: false }
    }
  }

  async #discard() {
    if (!this.adding || !this.saved || this.#passed || this.#kept) return
    this.saved = null
    try {
      await this.#host.port()?.providerRemove({ id: this.id, undo: true })
    } catch {
      // Already gone, or the host refused: the list read below shows what is there.
    }
    await this.#reread()
  }

  async #reread() {
    try {
      await this.#host.refresh()
    } catch {
      // The list keeps what it showed; the outcome of this form stands.
    }
  }
}

/** The form of a new provider, filled in from its preset. */
export function draftFromPreset(host: DraftHost, preset: Preset, kinds: readonly KindInfo[], label: string): ProviderDraft {
  return new ProviderDraft(host, {
    kind: kindFor(preset.kind, kinds),
    shape: preset.shape,
    label,
    endpoint: preset.endpoint,
    model: preset.model,
  })
}

/** The form of a saved provider. */
export function draftOfProvider(host: DraftHost, p: ProviderView): ProviderDraft {
  return new ProviderDraft(host, {
    kind: p.kind,
    shape: shapeOf(p.kind, p.endpoint),
    label: p.label,
    endpoint: p.endpoint,
    model: p.model,
    provider: p,
  })
}
