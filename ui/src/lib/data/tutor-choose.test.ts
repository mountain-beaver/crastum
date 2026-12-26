import { describe, expect, it } from 'vitest'
import { PortError } from '../bridge/port'
import type { ModelSet, ProviderView, TutorConfig, TutorPort } from '../bridge/tutor'
import { tutor } from './tutor.svelte'

const provider = (id: string, model: string): ProviderView => ({ id, kind: 'claude_cli', label: id, endpoint: '', model, needs_key: false, has_key: false, key_persistent: false })

/** A host that keeps two providers and refuses when told to. */
function host() {
  const state = { providers: [provider('a', 'opus'), provider('b', 'haiku')], active: 'a', calls: [] as unknown[], refuse: false }
  const config = (): TutorConfig => structuredClone({
    providers: state.providers,
    slots: { strong: null, cheap: state.active, vision: null },
    active: state.active,
    keyring: { available: false, enabled: false },
    kinds: [],
    price_table_date: '2026-01-01',
  })
  const port = {
    host: 'native',
    configGet: async () => config(),
    skillsGet: async () => [],
    generatedList: async () => [],
    modelSet: async (r: ModelSet) => {
      state.calls.push(['model', r])
      if (state.refuse) throw new PortError({ code: 'tutor', message: 'no', retryable: false, detail: { reason: 'invalid' } })
      const p = state.providers.find((x) => x.id === r.provider_id)!
      if (r.model !== undefined) p.model = r.model ?? ''
      if (r.effort !== undefined) p.effort = r.effort
      return config()
    },
    activeSet: async ({ provider_id }: { provider_id: string }) => {
      state.calls.push(['active', provider_id])
      state.active = provider_id
      return config().slots
    },
  }
  return { state, port: port as unknown as TutorPort }
}

describe('choosing a model and its effort', () => {
  it('sends only what changes, then makes the provider answer', async () => {
    const { state, port } = host()
    await tutor.use(port)
    await tutor.choose({ provider_id: 'a', effort: 'high' })
    await tutor.choose({ provider_id: 'b' })
    await tutor.choose({ provider_id: 'a', model: null })
    expect(state.calls).toEqual([
      ['model', { provider_id: 'a', effort: 'high' }],
      ['active', 'b'],
      ['model', { provider_id: 'a', model: null }],
      ['active', 'a'],
    ])
    expect([tutor.active?.id, tutor.active?.model, tutor.active?.effort, tutor.pending]).toEqual(['a', '', 'high', null])
  })

  it('keeps the old choice when the host refuses', async () => {
    const { state, port } = host()
    await tutor.use(port)
    state.refuse = true
    await expect(tutor.choose({ provider_id: 'b', model: 'sonnet' })).rejects.toBeInstanceOf(PortError)
    expect([tutor.active?.id, tutor.provider('b')?.model, tutor.pending]).toEqual(['a', 'haiku', null])
  })
})
