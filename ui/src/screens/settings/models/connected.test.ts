// Actions of the connected providers: the policy keeps every field, outcomes belong to their
// row, and focus has somewhere to go after a removal.
import { describe, expect, it } from 'vitest'
import { ConnectedActions, focusAfterRemove, policySave } from './connected.svelte'
import { fakeHost, refusal, view } from './fake-port.fixture'

describe('consent policy', () => {
  it('sends every current field, arguments included', () => {
    const p = view({ id: 'c', kind: 'custom_cli', endpoint: '/usr/bin/x', model: '', args: ['run'], has_key: true })
    expect(policySave(p, 'topic')).toEqual({ id: 'c', kind: 'custom_cli', label: p.label, endpoint: '/usr/bin/x', model: '', args: ['run'], consent_policy: 'topic' })
    expect(policySave(view({ id: 'd', kind: 'gemini_cli', endpoint: '/usr/bin/gemini' }), 'every').endpoint).toBe('')
  })

  it('keeps the key, and reports a refusal', async () => {
    const p = view({ id: 'a', has_key: true })
    const fake = fakeHost([p])
    const actions = new ConnectedActions({ ...fake.host, setActive: async () => {} })
    expect(await actions.setPolicy(p, 'every')).toBe(true)
    expect(fake.state.providers[0]).toMatchObject({ has_key: true, consent_policy: 'every' })
    fake.state.fail.save = refusal('invalid')
    expect(await actions.setPolicy(p, 'auto')).toBe(false)
    expect(actions.problems.a).toBe('invalid')
  })
})

describe('row actions', () => {
  it('keeps a test result per row, a thrown refusal included, and drops it on forget', async () => {
    const fake = fakeHost()
    const actions = new ConnectedActions({ ...fake.host, setActive: async () => Promise.reject(refusal('invalid')) })
    await actions.test('a')
    fake.state.fail.test = refusal('cli_not_installed')
    await actions.test('b')
    expect([actions.tests.a.code, actions.tests.b.code]).toEqual(['ok', 'cli_not_installed'])
    expect(fake.state.tested).toEqual([['a', 'ok'], ['b', 'cli_not_installed']])
    actions.forget('a')
    expect(actions.tests.a).toBeUndefined()
    expect(await actions.setActive('b')).toBe(false)
    expect(actions.problems.b).toBe('invalid')
  })

  it('removes, or says why it could not', async () => {
    const fake = fakeHost([view({ id: 'a' })])
    const actions = new ConnectedActions({ ...fake.host, setActive: async () => {} })
    fake.state.fail.remove = refusal('keyring_failed')
    expect(await actions.remove('a')).toBe(false)
    expect(actions.problems.a).toBe('keyring_failed')
    delete fake.state.fail.remove
    expect(await actions.remove('a')).toBe(true)
    expect(fake.state.providers).toEqual([])
  })

  it('moves focus to the next row, else the previous one, else nowhere', () => {
    expect(focusAfterRemove(['a', 'b', 'c'], 'b')).toBe('c')
    expect(focusAfterRemove(['a', 'b', 'c'], 'c')).toBe('b')
    expect(focusAfterRemove(['a'], 'a')).toBeNull()
    expect(focusAfterRemove(['a'], 'x')).toBeNull()
  })
})
