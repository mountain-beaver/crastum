// The tutor as the screens see it: the tutor port of this build (native commands or the web
// demo's local tutor), the model settings, the skill list with the learner's switches and
// instructions, and the saved generated packs (docs/tutor.md, docs/generation.md).
// Screens read these reactive fields; refusals come back as PortErrors with a reason code.
import { demoStorage } from '../demo/storage'
import { places } from './places.svelte'
import { isAlias } from './model-name'
import { PickQueue, type Pick } from './model-pick'
import { topicLabeller, withReplyHook } from './topic-label'
import { createHostTutor } from '$host-bridge'
import type { GeneratedItem, ProviderView, SkillInfo, SlotName, TutorConfig, TutorPort } from '../bridge/tutor'
import { locale, t } from '../i18n'
import { data } from './app.svelte'
import { newTopics } from './new-topics'
import { PortError } from '../bridge/port'

/** What the status dot of the answering model says. */
export type ModelStatus = 'ready' | 'attention' | 'signIn' | 'failed' | 'local'

/** A question may go out while its new topic is still being stored: it follows the topic. */
function afterCreation(port: TutorPort): TutorPort {
  return {
    ...port,
    chatSend: async (request, onEvent) => {
      if (!(await newTopics.stored(request.thread_id))) {
        throw new PortError({ code: 'not_found', message: 'the topic was not stored', retryable: false })
      }
      return port.chatSend(request, onEvent)
    },
  }
}

/** The port, naming an own topic after its first whole reply (topic-label.ts). */
function labelled(port: TutorPort): TutorPort {
  const KEY = 'labelled-topics'
  const asked = () => demoStorage.getJson<string[]>(KEY) ?? []
  return withReplyHook(port, topicLabeller({
    thread: (id) => data.threadSummary(id),
    places: () => places.port,
    refresh: async (id) => {
      await data.call(() => data.refresh(id))
      await places.refresh()
    },
    locale: () => locale.current,
    asked: { has: (id) => asked().includes(id), add: (id) => demoStorage.setJson(KEY, [...asked(), id].slice(-500)) },
  }))
}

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

  /** The model or effort being saved: the pickers show it before the host answers. */
  pending: Pick | null = $state.raw(null)
  #picks = new PickQueue(
    (pick) => this.#send(pick),
    (pending) => (this.pending = pending),
  )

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
      if (given) this.#port = this.#named(labelled(afterCreation(given)))
      else {
        await data.start()
        const content = data.port
        if (!content) return
        this.#port = this.#named(labelled(afterCreation(await createHostTutor(content, () => data.prefs.skills_off))))
      }
      await Promise.all([this.refreshConfig(), this.refreshSkills(), this.refreshGenerated()])
    } catch {
      // No tutor at all: the screens say so where it matters; the lessons still work.
    } finally {
      this.ready = true
    }
  }

  /** A provider without a fixed model learns its name from the reply: read the settings again. */
  #named(port: TutorPort): TutorPort {
    return withReplyHook(port, () => {
      const p = this.active
      if (p && (!p.model || isAlias(p.model))) void this.refreshConfig()
    })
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

  /** Whether a provider cannot answer without a key. The host decides: a server on this computer or in the home network can. */
  needsKey(p: ProviderView): boolean {
    return p.needs_key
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

  /**
   * Makes this provider answer, with this model and effort. Picks made while one is being saved
   * are sent after it, the latest winning. A refusal is thrown (PortError), and the settings are
   * read again, so the old choice comes back.
   */
  choose(pick: Pick): Promise<void> {
    return this.#picks.push(pick)
  }

  async #send({ provider_id, model, effort }: Pick) {
    const port = this.#port
    if (!port || !this.config) return
    try {
      if (model !== undefined || effort !== undefined)
        this.config = await port.modelSet({ provider_id, ...(model !== undefined && { model }), ...(effort !== undefined && { effort }) })
      if (this.active?.id !== provider_id) await this.setActive(provider_id)
    } catch (e) {
      await this.refreshConfig()
      throw e
    }
  }

  /** Who answers the tutor exchange here: the web demo, the cheap slot's provider or the local tutor. */
  sourceLabel(): string {
    if (data.host === 'web') return t('common.demo.web')
    return this.slot('cheap')?.label ?? t('common.tutor.local')
  }
}

export const tutor = new TutorState()
