import { describe, expect, it } from 'vitest'
import { destinationDirty, destinationOf, keyWillClear } from './provider-form'

const saved = { kind: 'anthropic' as const, endpoint: 'https://api.anthropic.com', has_key: true }

describe('provider form key clear', () => {
  it('a new kind clears the saved key', () => {
    expect(keyWillClear(saved, { kind: 'open_ai_compatible', endpoint: saved.endpoint })).toBe(true)
  })

  it('a new endpoint origin clears the saved key', () => {
    expect(keyWillClear(saved, { kind: 'anthropic', endpoint: 'https://proxy.example.org' })).toBe(true)
    expect(keyWillClear(saved, { kind: 'anthropic', endpoint: 'https://api.anthropic.com:8443' })).toBe(true)
    expect(keyWillClear(saved, { kind: 'anthropic', endpoint: 'http://api.anthropic.com' })).toBe(true)
  })

  it('the same origin with another path or spacing keeps the key', () => {
    expect(keyWillClear(saved, { kind: 'anthropic', endpoint: ' https://API.anthropic.com/v1 ' })).toBe(false)
    expect(keyWillClear(saved, { kind: 'anthropic', endpoint: saved.endpoint })).toBe(false)
  })

  it('no key or a new provider: nothing to clear', () => {
    expect(keyWillClear({ ...saved, has_key: false }, { kind: 'ollama', endpoint: 'http://127.0.0.1:11434' })).toBe(false)
    expect(keyWillClear(null, { kind: 'ollama', endpoint: 'http://127.0.0.1:11434' })).toBe(false)
    expect(destinationDirty(null, { kind: 'ollama', endpoint: 'x' })).toBe(false)
  })

  it('without a key the change is still unsaved, so Test waits for the save', () => {
    expect(destinationDirty({ ...saved, has_key: false }, { kind: 'anthropic', endpoint: 'https://other.example' })).toBe(true)
  })

  it('program paths compare as written', () => {
    expect(destinationOf(' /usr/bin/claude ')).toBe('/usr/bin/claude')
    expect(keyWillClear({ kind: 'claude_cli', endpoint: '/usr/bin/claude', has_key: true }, { kind: 'claude_cli', endpoint: '/opt/claude' })).toBe(true)
  })
})
