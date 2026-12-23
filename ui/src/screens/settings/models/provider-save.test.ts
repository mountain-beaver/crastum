// Save & Test: what each failing step leaves behind, retry, close and keep, one submit at a
// time, and a key that never outlives the sheet or reaches an error.
import { describe, expect, it } from 'vitest'
import { fakeHost, refusal, view, type Call } from './fake-port.fixture'
import { PRESETS } from './presets'
import { draftFromPreset, draftOfProvider, type DraftHost, type Failure } from './provider-save.svelte'

const KEY = 'sk-canary-123456'
const preset = (id: string) => PRESETS.find((p) => p.id === id)!

function adding(id = 'anthropic') {
  const fake = fakeHost()
  const unseen: Failure[] = []
  const host: DraftHost = { ...fake.host, unseen: (f) => unseen.push(f) }
  const draft = draftFromPreset(host, preset(id), [], 'Mine')
  draft.key = KEY
  return { ...fake, draft, unseen }
}

function deferred() {
  let resolve!: () => void
  const promise = new Promise<void>((r) => (resolve = r))
  return { promise, resolve }
}

describe('a new provider', () => {
  it('saves, sets the key and tests in one submit, then forgets the key', async () => {
    const { draft, state } = adding()
    expect(await draft.submit()).toBe('connected')
    expect(state.calls).toEqual(['save', 'key', 'test'])
    expect(state.saves[0]).toEqual({ id: draft.id, kind: 'anthropic', label: 'Mine', endpoint: 'https://api.anthropic.com', model: 'claude-sonnet-5-6' })
    expect(state.keys).toEqual([KEY])
    expect(state.tested).toEqual([[draft.id, 'ok']])
    expect(draft.key).toBe('')
    expect(state.refreshes).toBe(1)
    await draft.close()
    expect(state.providers).toHaveLength(1)
    expect(await draft.submit()).toBe('ignored')
  })

  it('takes the spelling of the kind the host reports', () => {
    const kinds = [{ kind: 'open_ai_compatible' as const, offered: true, needs_key: true, default_endpoint: '' }]
    expect(draftFromPreset(fakeHost().host, preset('openai'), kinds, 'x').kind).toBe('open_ai_compatible')
  })

  it.each<[Call, string]>([
    ['save', 'save'],
    ['key', 'key'],
    ['test', 'test'],
  ])('a failing %s keeps what was typed and names the reason, not the key', async (call, step) => {
    const { draft, state } = adding()
    state.fail[call] = refusal('http_unauthorized')
    expect(await draft.submit()).toBe('failed')
    expect(draft.failure).toEqual({ step, code: 'http_unauthorized', stored: step !== 'save' })
    // Once the host has the key, the page has it no more.
    expect([draft.label, draft.key, draft.busy]).toEqual(['Mine', call === 'test' ? '' : KEY, false])
    expect(draft.canKeep).toBe(step !== 'save')
    expect(JSON.stringify(draft.failure)).not.toContain(KEY)
  })

  it('never repeats a reason it does not know, such as one holding the key', async () => {
    const { draft, state } = adding()
    state.fail.key = refusal(`bad key ${KEY}`)
    await draft.submit()
    expect(draft.failure?.code).toBe('internal')
  })

  it('a test that answers with a reason is a failure; a retry uses the same ID', async () => {
    const { draft, state } = adding()
    state.code = 'http_unauthorized'
    expect(await draft.submit()).toBe('failed')
    expect(draft.failure).toEqual({ step: 'test', code: 'http_unauthorized', stored: true })
    state.code = 'ok'
    expect(await draft.submit()).toBe('connected')
    expect(state.saves.map((s) => s.id)).toEqual([draft.id, draft.id])
    expect(state.providers).toHaveLength(1)
  })

  it('closing after a failed test removes the provider and clears the key', async () => {
    const { draft, state, unseen } = adding()
    state.code = 'http_unauthorized'
    await draft.submit()
    await draft.close()
    await draft.close()
    expect(state.calls.filter((c) => c === 'remove')).toHaveLength(1)
    expect(state.providers).toEqual([])
    expect(draft.key).toBe('')
    // The learner saw the reason in the sheet: nothing is said again.
    expect(unseen).toEqual([])
  })

  it('a later refused save still leaves the earlier profile to be removed', async () => {
    const { draft, state } = adding()
    state.code = 'cli_failed'
    await draft.submit()
    state.fail.save = refusal('invalid')
    await draft.submit()
    await draft.close()
    expect(state.providers).toEqual([])
  })

  it('closing without a saved profile removes nothing', async () => {
    const { draft, state } = adding()
    state.fail.save = refusal('invalid')
    await draft.submit()
    await draft.close()
    expect(state.calls).toEqual(['save'])
  })

  it('"Keep it anyway" keeps the profile', async () => {
    const { draft, state } = adding()
    state.code = 'http_server_error'
    await draft.submit()
    expect(draft.keep()).toBe(true)
    await draft.close()
    expect(state.providers).toHaveLength(1)
    expect(draft.key).toBe('')
  })

  it('a double submit sends once', async () => {
    const { draft, state } = adding()
    const first = draft.submit()
    expect(await draft.submit()).toBe('ignored')
    await first
    expect(state.calls).toEqual(['save', 'key', 'test'])
  })

  it('closing while it saves finishes the request and removes a provider that fails', async () => {
    const { draft, state, unseen } = adding()
    const gate = deferred()
    state.hold = gate.promise
    state.code = 'network_unreachable'
    const running = draft.submit()
    await draft.close()
    expect(draft.key).toBe('')
    expect(state.calls).toEqual(['save'])
    gate.resolve()
    await running
    expect(state.calls).toEqual(['save', 'key', 'test', 'remove'])
    expect(state.providers).toEqual([])
    expect(unseen.map((f) => f.code)).toEqual(['network_unreachable'])
  })

  it('asks for what is missing before anything is sent', async () => {
    const { draft, state } = adding('openrouter')
    draft.label = ' '
    expect([await draft.submit(), draft.invalid]).toEqual(['invalid', 'label'])
    draft.label = 'OR'
    draft.key = '  '
    expect([await draft.submit(), draft.invalid]).toEqual(['invalid', 'key'])
    draft.key = KEY
    expect([await draft.submit(), draft.invalid]).toEqual(['invalid', 'model'])
    expect(state.calls).toEqual([])
    const cli = adding('cli')
    expect([await cli.draft.submit(), cli.draft.invalid]).toEqual(['invalid', 'program'])
    const custom = adding('compatible')
    expect([await custom.draft.submit(), custom.draft.invalid]).toEqual(['invalid', 'endpoint'])
    custom.draft.endpoint = 'http://127.0.0.1:8080/v1'
    custom.draft.key = ''
    expect(await custom.draft.submit()).toBe('connected')
    expect(custom.state.calls).toEqual(['save', 'test'])
  })

  it('a custom CLI takes the picked program and one argument per line', async () => {
    const { draft, state } = adding('cli')
    await draft.pickProgram()
    expect(draft.endpoint).toBe('')
    state.picked = '/usr/bin/opencode'
    await draft.pickProgram()
    draft.args = 'run\n\n --quiet \n'
    expect(await draft.submit()).toBe('connected')
    expect(state.saves[0]).toMatchObject({ kind: 'custom_cli', endpoint: '/usr/bin/opencode', args: ['run', '--quiet'] })
  })
})

describe('an edited provider', () => {
  const saved = view({ id: 'p-1', has_key: true, consent_policy: 'every' })

  it('keeps the key when the field is empty and is never removed after a failed test', async () => {
    const fake = fakeHost([saved])
    const draft = draftOfProvider(fake.host, saved)
    expect([draft.key, draft.id, draft.adding]).toEqual(['', 'p-1', false])
    fake.state.code = 'http_rate_limited'
    expect(await draft.submit()).toBe('failed')
    expect(fake.state.calls).toEqual(['save', 'test'])
    expect(draft.canKeep).toBe(false)
    await draft.close()
    expect(fake.state.providers).toHaveLength(1)
    expect(fake.state.providers[0]).toMatchObject({ has_key: true, consent_policy: 'every' })
  })

  it('sends no path for a CLI the host finds itself', async () => {
    const cli = view({ id: 'p-2', kind: 'claude_cli', endpoint: '/usr/bin/claude', model: '' })
    const fake = fakeHost([cli])
    await draftOfProvider(fake.host, cli).submit()
    expect(fake.state.saves[0]).toEqual({ id: 'p-2', kind: 'claude_cli', label: cli.label, endpoint: '', model: '' })
  })

  it('says that a new address clears the key, and clears a key on request', async () => {
    const own = view({ id: 'p-3', kind: 'open_ai_compatible', endpoint: 'https://a.example/v1', has_key: true })
    const fake = fakeHost([own])
    const draft = draftOfProvider(fake.host, own)
    expect(draft.shape.endpoint).toBe(true)
    draft.endpoint = 'https://b.example/v1'
    expect(draft.keyClears).toBe(true)
    expect(await draft.clearKey()).toBe(true)
    expect([draft.saved?.has_key, draft.keyClears]).toEqual([false, false])
  })
})
