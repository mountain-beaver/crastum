// Actions of the connected providers: test, consent policy, set active, remove. Each row keeps
// its own test result and refusal.
import { reasonOf, type ConsentPolicy, type ProviderSave, type ProviderView, type TutorPort } from '../../../lib/bridge/tutor'
import { hostFindsProgram } from './presets'

export const POLICIES: readonly ConsentPolicy[] = ['auto', 'topic', 'every']

/** Every current field of a saved provider with a new policy. The same kind and address keep the key. */
export function policySave(p: ProviderView, consent_policy: ConsentPolicy): ProviderSave {
  return {
    id: p.id,
    kind: p.kind,
    label: p.label,
    endpoint: hostFindsProgram(p.kind) ? '' : p.endpoint,
    model: p.model,
    args: p.args ?? [],
    consent_policy,
  }
}

/** The row that takes the focus when `removed` goes: the next one, else the previous one. */
export function focusAfterRemove(ids: readonly string[], removed: string): string | null {
  const at = ids.indexOf(removed)
  if (at < 0) return null
  return ids[at + 1] ?? ids[at - 1] ?? null
}

export interface TestState {
  testing: boolean
  code?: string
  models?: string[]
}

export interface ConnectedDeps {
  port(): TutorPort | null
  refresh(): Promise<unknown>
  tested(id: string, code: string): void
  setActive(id: string): Promise<void>
}

export class ConnectedActions {
  tests: Record<string, TestState> = $state({})
  /** The reason code of the last refused action of a row. */
  problems: Record<string, string> = $state({})
  #saving = new Set<string>()
  #deps: ConnectedDeps

  constructor(deps: ConnectedDeps) {
    this.#deps = deps
  }

  /** Drops an outcome that no longer describes the provider (it is being edited). */
  forget(id: string) {
    delete this.tests[id]
    delete this.problems[id]
  }

  async test(id: string): Promise<void> {
    const port = this.#deps.port()
    if (!port || this.tests[id]?.testing) return
    this.forget(id)
    this.tests[id] = { testing: true }
    let result: { code: string; models?: string[] }
    try {
      result = await port.test({ id })
    } catch (e) {
      result = { code: reasonOf(e) }
    }
    this.#deps.tested(id, result.code)
    this.tests[id] = { testing: false, ...result }
  }

  /** False when nothing was saved: the control then shows the stored policy again. */
  async setPolicy(p: ProviderView, policy: ConsentPolicy): Promise<boolean> {
    const port = this.#deps.port()
    if (!port || this.#saving.has(p.id)) return false
    this.#saving.add(p.id)
    delete this.problems[p.id]
    try {
      await port.providerSave(policySave(p, policy))
      await this.#deps.refresh()
      return true
    } catch (e) {
      this.problems[p.id] = reasonOf(e)
      return false
    } finally {
      this.#saving.delete(p.id)
    }
  }

  async setActive(id: string): Promise<boolean> {
    delete this.problems[id]
    try {
      await this.#deps.setActive(id)
      return true
    } catch (e) {
      this.problems[id] = reasonOf(e)
      return false
    }
  }

  async remove(id: string): Promise<boolean> {
    const port = this.#deps.port()
    if (!port) return false
    delete this.problems[id]
    try {
      await port.providerRemove({ id })
    } catch (e) {
      this.problems[id] = reasonOf(e)
      return false
    }
    this.forget(id)
    await this.#deps.refresh()
    return true
  }
}
