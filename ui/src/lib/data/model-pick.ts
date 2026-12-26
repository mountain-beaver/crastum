// A choice of model and effort on its way to the host: one request at a time, the picks made
// meanwhile joined into the next one, and what the pickers show before the host has answered.
import type { ModelSet, TutorConfig } from '../bridge/tutor'

export type Pick = ModelSet

/** A later pick of the same provider adds to the earlier one; of another provider it replaces it. */
export function joinPicks(a: Pick | null, b: Pick): Pick {
  return a && a.provider_id === b.provider_id ? { ...a, ...b } : b
}

/** The settings as they will read once the pick is saved; the default effort of a new model is the host's to say. */
export function withPick(config: TutorConfig | null, pick: Pick | null): TutorConfig | null {
  if (!config || !pick) return config
  const { provider_id: id, model, effort } = pick
  const providers = config.providers.map((p) =>
    p.id === id ? { ...p, ...(model !== undefined && { model: model ?? '', default_effort: undefined }), ...(effort !== undefined && { effort }) } : p,
  )
  return { ...config, providers, active: id, slots: { ...config.slots, cheap: id } }
}

export class PickQueue {
  #sending: Pick | null = null
  #next: Pick | null = null
  #done: Promise<void> | null = null

  constructor(
    private send: (pick: Pick) => Promise<void>,
    private show: (pending: Pick | null) => void,
  ) {}

  /** Resolves when everything picked so far is saved; a refusal drops what waits and throws. */
  push(pick: Pick): Promise<void> {
    this.#next = joinPicks(this.#next, pick)
    this.show(this.#sending ? joinPicks(this.#sending, this.#next) : this.#next)
    this.#done ??= this.#run()
    return this.#done
  }

  async #run() {
    try {
      // Starts after `push` has stored the promise.
      await null
      while (this.#next) {
        this.#sending = this.#next
        this.#next = null
        await this.send(this.#sending)
      }
    } finally {
      this.#sending = null
      this.#next = null
      this.#done = null
      this.show(null)
    }
  }
}
