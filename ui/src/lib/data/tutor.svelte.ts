// The tutor as the screens see it: the tutor port of this build (native commands or the web
// demo's local tutor), the model settings, the skill list with the learner's switches and
// instructions, and the saved generated packs (docs/tutor.md, docs/generation.md).
// Screens read these reactive fields; refusals come back as PortErrors with a reason code.
import { createHostTutor } from '$host-bridge'
import type { GeneratedItem, ProviderView, SkillInfo, SlotName, TutorConfig, TutorPort } from '../bridge/tutor'
import { t } from '../i18n'
import { data } from './app.svelte'

/** What the status dot of the answering model says. */
export type ModelStatus = 'ready' | 'attention' | 'signIn' | 'failed' | 'local'

const onThisComputer = (endpoint: string) => /^https?:\/\/(localhost|127(\.\d{1,3}){3}|\[::1\])(:\d+)?(\/|$)/i.test(endpoint)

class TutorState {
  /** Settings of the desktop host; null in the web demo or before they are read. */
  config: TutorConfig | null = $state.raw(null)
  skills: SkillInfo[] = $state.raw([])
  generated: GeneratedItem[] = $state.raw([])
  ready = $state(false)
  /** Providers whose last test in this window said that the learner must sign in first. */
  #signedOut: string[] = $state.raw([])
  /** Providers whose last test failed for another reason. */
  #failed: string[] = $state.raw([])

  // Reactive: controls that need the port (PDF import, Build a lesson) enable once it connects.
  #port: TutorPort | null = $state.raw(null)
  #starting: Promise<void> | null = null

  get port(): TutorPort | null {
    return this.#port
  }

  get host(): 'native' | 'web' | null {
    return this.#port?.host ?? null
  }

  /** Connects the tutor of this build (after the content port) and reads its settings. */
  start(port?: TutorPort): Promise<void> {
    this.#starting ??= this.#load(port)
    return this.#starting
  }

  /** Starts again on this port (unit tests). */
  use(port: TutorPort): Promise<void> {
    this.#starting = this.#load(port)
    return this.#starting
  }

  async #load(given?: TutorPort) {
    try {
      if (given) this.#port = given
      else {
        await data.start()
        const content = data.port
        if (!content) return
        this.#port = await createHostTutor(content, () => data.prefs.skills_off)
      }
      await Promise.all([this.refreshConfig(), this.refreshSkills(), this.refreshGenerated()])
    } catch {
      // No tutor at all: the screens say so where it matters; the lessons still work.
    } finally {
      this.ready = true
    }
  }

  async refreshConfig() {
    if (this.#port?.host !== 'native') return
    this.config = await this.#port.configGet().catch(() => this.config)
  }

  async refreshSkills() {
    if (!this.#port) return
    this.skills = await this.#port.skillsGet().catch(() => this.skills)
  }

  async refreshGenerated() {
    if (this.#port?.host !== 'native') return
    this.generated = await this.#port.generatedList().catch(() => this.generated)
  }

  putGenerated(item: GeneratedItem) {
    this.generated = [item, ...this.generated.filter((g) => g.pack_id !== item.pack_id)]
  }

  generatedPack(packId: string | null | undefined): GeneratedItem | undefined {
    return packId ? this.generated.find((g) => g.pack_id === packId) : undefined
  }

  provider(id: string | null | undefined): ProviderView | undefined {
    return id ? this.config?.providers.find((p) => p.id === id) : undefined
  }

  /** The provider bound to a slot, if any. */
  slot(slot: SlotName): ProviderView | undefined {
    return this.provider(this.config?.slots[slot])
  }

  /** The provider that answers in the chat, if one is connected. */
  get active(): ProviderView | undefined {
    return this.slot('cheap')
  }

  /** Whether a provider cannot answer without a key. A server on this computer (LM Studio, llama.cpp) can. */
  needsKey(p: ProviderView): boolean {
    if (p.kind === 'open_ai_compatible' && onThisComputer(p.endpoint)) return false
    return this.config?.kinds.find((k) => k.kind === p.kind)?.needs_key ?? false
  }

  /**
   * What the status dot says. `ready`: a provider is connected; `attention`: it has no key yet;
   * `signIn`: its last test asked for a sign-in; `failed`: its last test failed; `local`: no provider, the local tutor answers.
   */
  statusOf(p: ProviderView | undefined = this.active): ModelStatus {
    if (!p) return 'local'
    if (this.#signedOut.includes(p.id)) return 'signIn'
    return this.needsKey(p) && !p.has_key
      ? 'attention'
      : this.#failed.includes(p.id)
        ? 'failed'
        : 'ready'
  }

  /** A provider was tested, or it answered: remembers whether it waits for a sign-in or failed. */
  noteTest(id: string, code: string) {
    if (code === 'cancelled') return
    const signIn = code === 'cli_not_authenticated'
    const without = (ids: string[]) => ids.filter((x) => x !== id)
    this.#signedOut = signIn ? [...without(this.#signedOut), id] : without(this.#signedOut)
    this.#failed = signIn || code === 'ok' || code === 'valid' ? without(this.#failed) : [...without(this.#failed), id]
  }

  /** Makes a connected provider answer in the chat. A refusal is thrown (PortError). */
  async setActive(id: string) {
    if (!this.#port || !this.config) return
    const slots = await this.#port.activeSet({ provider_id: id })
    this.config = { ...this.config, slots, active: slots.cheap }
  }

  /** Who answers the tutor exchange here: the web demo, the cheap slot's provider or the local tutor. */
  sourceLabel(): string {
    if (data.host === 'web') return t('common.demo.web')
    return this.slot('cheap')?.label ?? t('common.tutor.local')
  }
}

export const tutor = new TutorState()
