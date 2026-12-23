// A fake desktop host for the tests of the Models settings: it keeps providers in memory,
// records every call and fails where a test says so.
import { PortError } from '../../../lib/bridge/port'
import type { ProviderSave, ProviderView, TutorPort } from '../../../lib/bridge/tutor'

export type Call = 'save' | 'key' | 'keyClear' | 'test' | 'remove' | 'detect' | 'pick'

export function view(over: Partial<ProviderView> & { id: string }): ProviderView {
  return { kind: 'anthropic', label: 'Anthropic API', endpoint: 'https://api.anthropic.com', model: 'm', consent_policy: 'auto', has_key: false, key_persistent: false, ...over }
}

export const refusal = (code: string) => new PortError({ code: 'tutor', message: 'refused', retryable: false, detail: { reason: code } })

export function fakeHost(providers: ProviderView[] = []) {
  const state = {
    providers: [...providers],
    calls: [] as Call[],
    saves: [] as ProviderSave[],
    keys: [] as string[],
    tested: [] as [string, string][],
    refreshes: 0,
    /** What the next calls do: throw for a step, or answer the test with a code. */
    fail: {} as Partial<Record<Call, unknown>>,
    code: 'ok',
    picked: null as string | null,
    hold: null as Promise<void> | null,
  }
  const call = async (name: Call) => {
    state.calls.push(name)
    if (state.hold) await state.hold
    if (state.fail[name]) throw state.fail[name]
  }
  const put = (p: ProviderView) => {
    const at = state.providers.findIndex((x) => x.id === p.id)
    if (at < 0) state.providers.push(p)
    else state.providers[at] = p
    return p
  }
  const port = {
    host: 'native',
    providerSave: async (r: ProviderSave) => {
      await call('save')
      state.saves.push(r)
      const old = state.providers.find((p) => p.id === r.id)
      const same = !!old && old.kind === r.kind && old.endpoint === r.endpoint
      return put(view({ ...old, ...r, consent_policy: r.consent_policy ?? old?.consent_policy ?? 'auto', has_key: same && old.has_key }))
    },
    keySet: async (r: { id: string; key: string }) => {
      await call('key')
      state.keys.push(r.key)
      return put({ ...state.providers.find((p) => p.id === r.id)!, has_key: true })
    },
    keyClear: async (r: { id: string }) => {
      await call('keyClear')
      return put({ ...state.providers.find((p) => p.id === r.id)!, has_key: false })
    },
    test: async () => {
      await call('test')
      return { code: state.code }
    },
    providerRemove: async (r: { id: string }) => {
      await call('remove')
      state.providers = state.providers.filter((p) => p.id !== r.id)
    },
    programPick: async () => {
      await call('pick')
      return state.picked === null ? null : { path: state.picked }
    },
  } as unknown as TutorPort
  const host = {
    port: () => port,
    refresh: async () => {
      state.refreshes += 1
    },
    tested: (id: string, code: string) => void state.tested.push([id, code]),
  }
  return { state, port, host }
}
