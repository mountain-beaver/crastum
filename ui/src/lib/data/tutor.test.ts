// What the chip says about a model after its test, and after it answers.
import { beforeEach, describe, expect, it } from 'vitest'
import type { ProviderView, TutorConfig } from '../bridge/tutor'
import { tutor } from './tutor.svelte'

const P = { id: 'p1', kind: 'ollama', label: 'Ollama', has_key: false } as ProviderView

describe('the status of a model', () => {
  beforeEach(() => {
    tutor.config = { kinds: [{ kind: 'ollama', needs_key: false }], providers: [P] } as unknown as TutorConfig
    tutor.noteTest('p1', 'ok')
  })

  it('is failed after a failed test, until it answers', () => {
    expect(tutor.statusOf(P)).toBe('ready')
    tutor.noteTest('p1', 'network')
    expect(tutor.statusOf(P)).toBe('failed')
    tutor.noteTest('p1', 'valid')
    expect(tutor.statusOf(P)).toBe('ready')
  })

  it('tells a sign-in from a failure, and a cancelled test changes nothing', () => {
    tutor.noteTest('p1', 'cli_not_authenticated')
    expect(tutor.statusOf(P)).toBe('signIn')
    tutor.noteTest('p1', 'cancelled')
    expect(tutor.statusOf(P)).toBe('signIn')
    tutor.noteTest('p1', 'timeout')
    expect(tutor.statusOf(P)).toBe('failed')
  })

  it('asks a server on this computer for no key, and one on the network for its key', () => {
    const kinds = [{ kind: 'open_ai_compatible', needs_key: true }]
    const at = (endpoint: string) => ({ ...P, kind: 'open_ai_compatible', endpoint }) as ProviderView
    tutor.config = { kinds, providers: [] } as unknown as TutorConfig
    for (const local of ['http://127.0.0.1:1234/v1', 'http://localhost:8080/v1', 'http://[::1]:1234']) expect(tutor.statusOf(at(local))).toBe('ready')
    for (const far of ['https://api.openai.com/v1', 'https://localhost.example.com/v1', 'http://127.0.0.1.example.com']) expect(tutor.statusOf(at(far))).toBe('attention')
  })
})
