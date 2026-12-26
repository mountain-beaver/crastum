// Actions of the connected providers: outcomes belong to their row and focus has somewhere to go after a removal.
import { describe, expect, it } from 'vitest'
import { ConnectedActions, focusAfterRemove } from './connected.svelte'
import { fakeHost, refusal, view } from './fake-port.fixture'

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
