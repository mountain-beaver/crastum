import { describe, expect, it } from 'vitest'
import type { DetectedLocal, ProviderView } from '../../../lib/bridge/tutor'
import type { ModelStatus } from '../../../lib/data/tutor.svelte'
import { cardsOf, type CardsInput } from './detected.svelte'
import { view } from './fake-port.fixture'
import { offlinePatch, phraseOf, rowKeyOf, rowsOf, serviceOf, stepOf, stillBound, type PhraseInput, type StatusOf } from './makers'

const OLLAMA = 'http://127.0.0.1:11434'
const nothing: DetectedLocal = {
  clis: [
    { kind: 'claude_cli', program: 'claude', path: null, version_ok: false },
    { kind: 'codex_cli', program: 'codex', path: null, version_ok: false },
    { kind: 'gemini_cli', program: 'gemini', path: null, version_ok: false },
  ],
  ollama: null,
}
const withCli = (kind: 'claude_cli' | 'codex_cli', version_ok = true): DetectedLocal => ({
  ...nothing,
  clis: nothing.clis.map((c) => (c.kind === kind ? { ...c, path: '/usr/bin/x', version_ok } : c)),
})

const cards = (over: Partial<CardsInput> = {}) =>
  cardsOf({ detected: nothing, looking: false, providers: [], activeId: null, signedOut: () => false, ollamaDefault: OLLAMA, ...over })

const ready = (): ModelStatus => 'ready'
const phrase = (over: Partial<PhraseInput> = {}) =>
  phraseOf({ web: false, read: true, providers: [], activeId: null, statusOf: ready, cards: cards(), looking: false, problem: () => null, ...over })

const claude = view({ id: 'a', kind: 'claude_cli', label: 'Claude Code CLI', endpoint: '' })
const key = view({ id: 'b' })
const own = view({ id: 'c', kind: 'openai_compatible', label: 'Lab box', endpoint: 'http://10.0.0.5:8000/v1' })
const farOllama = view({ id: 'd', kind: 'ollama', label: 'Ollama at home', endpoint: 'http://192.168.1.4:11434' })

const row = (providers: ProviderView[], k: string, over: Partial<CardsInput> = {}, statusOf: StatusOf = ready) =>
  rowsOf({ providers, cards: cards({ providers, ...over }), statusOf }).find((r) => r.key === k)

describe('who a provider is', () => {
  it('is known by its kind or by the host of its address', () => {
    expect(serviceOf('claude_cli')).toBe('claude')
    expect(serviceOf('codex_cli')).toBe('openai')
    expect(serviceOf('open_ai_compatible', 'https://api.openai.com/v1')).toBe('openai')
    expect(serviceOf('openai_compatible', 'https://generativelanguage.googleapis.com/v1beta/openai')).toBe('gemini')
    expect(serviceOf('openai_compatible', 'https://openrouter.ai/api/v1')).toBe('openrouter')
    expect(serviceOf('anthropic', 'https://api.anthropic.com')).toBe('claude')
    expect(serviceOf('anthropic')).toBe('claude')
  })

  it('is the learner’s own on any other address', () => {
    expect(rowKeyOf(own)).toBe('own:c')
    expect(serviceOf('anthropic', 'https://proxy.example/v1')).toBeNull()
    expect(serviceOf('openai_compatible', 'https://api.openai.com.evil.example/v1')).toBeNull()
    expect(serviceOf('custom_cli', '/usr/bin/mine')).toBeNull()
    expect(serviceOf('openai_compatible', 'not an address')).toBeNull()
  })

  it('keeps Ollama on another address under Ollama', () => {
    expect(rowKeyOf(farOllama)).toBe('ollama')
    // It is not the Ollama that was found, so that one can still be connected.
    const found = row([farOllama], 'ollama', { detected: { ...nothing, ollama: { endpoint: OLLAMA, models: ['qwen3'] } } })
    expect(found?.providers).toEqual([farOllama])
    expect(found?.card?.action).toBe('connect')
  })
})

describe('the rows', () => {
  it('name every maker once, several profiles of one maker together, a custom one on its own', () => {
    const rows = rowsOf({ providers: [claude, key, own], cards: cards(), statusOf: ready })
    expect(rows.map((r) => r.key)).toEqual(['claude', 'openai', 'gemini', 'opencode', 'ollama', 'openrouter', 'own:c', 'other'])
    expect(rows[0].providers.map((p) => p.id)).toEqual(['a', 'b'])
    expect(rows.at(-1)?.providers).toEqual([])
  })

  it('say Add, Install, Found, Ready or Broken before anything is connected', () => {
    expect(row([], 'claude')?.state).toBe('add')
    expect(row([], 'ollama')?.state).toBe('install')
    expect(row([], 'claude', { detected: withCli('claude_cli') })?.state).toBe('found')
    expect(row([], 'openai', { detected: withCli('codex_cli', false) })?.state).toBe('broken')
    expect(row([], 'ollama', { detected: { ...nothing, ollama: { endpoint: OLLAMA, models: ['qwen3'] } } })?.state).toBe('ready')
    expect(row([], 'ollama', { detected: { ...nothing, ollama: { endpoint: OLLAMA, models: [] } } })?.state).toBe('found')
  })

  it('claim nothing about a program while detection is unknown', () => {
    expect(row([], 'ollama', { detected: null })?.state).toBeNull()
    expect(row([], 'claude', { detected: null, looking: true })?.state).toBe('add')
  })

  it('speak of the best profile of a maker', () => {
    const one = (status: ModelStatus) => row([key], 'claude', {}, () => status)?.state
    expect(['ready', 'signIn', 'attention', 'failed'].map((s) => one(s as ModelStatus))).toEqual(['connected', 'signIn', 'noKey', 'broken'])
    const mixed = (p: ProviderView): ModelStatus => (p.id === 'a' ? 'failed' : 'ready')
    expect(row([claude, key], 'claude', {}, mixed)?.state).toBe('connected')
  })
})

describe('the phrase', () => {
  it('follows the settings: web, reading, unreadable', () => {
    expect(phrase({ web: true }).state).toBe('web')
    expect(phrase({ providers: null, read: false }).state).toBe('reading')
    expect(phrase({ providers: null }).state).toBe('unreadable')
  })

  it('says who answers and why it cannot', () => {
    const of = (status: ModelStatus) => phrase({ providers: [key], activeId: 'b', statusOf: () => status })
    expect(of('ready')).toMatchObject({ state: 'answering', row: 'claude', provider: key })
    expect(of('attention').state).toBe('noKey')
    expect(of('signIn').state).toBe('signIn')
    expect(of('failed').state).toBe('failed')
  })

  it('offers a found program when nothing answers, and keeps a waiting sign-in in front', () => {
    const found = cards({ detected: withCli('claude_cli') })
    expect(phrase({ cards: found })).toMatchObject({ state: 'ready', row: 'claude', provider: null })
    expect(phrase({ cards: found, problem: () => 'cli_failed' }).state).toBe('failed')
    const codex = view({ id: 'x', kind: 'codex_cli', endpoint: '' })
    const waiting = cards({ detected: withCli('codex_cli'), providers: [codex], signedOut: () => true })
    expect(phrase({ providers: [codex], cards: waiting, statusOf: () => 'signIn' })).toMatchObject({ state: 'signIn', row: 'openai', provider: null })
  })

  it('gives the program’s own step to the phrase only when it is the step to take', () => {
    const codex = view({ id: 'x', kind: 'codex_cli', endpoint: '' })
    const linked = cards({ detected: withCli('codex_cli'), providers: [codex], activeId: 'x' })
    expect(stepOf(phrase({ providers: [codex], activeId: 'x', cards: linked }))).toBeNull()
    const waiting = cards({ detected: withCli('codex_cli'), providers: [codex], activeId: 'x', signedOut: () => true })
    expect(stepOf(phrase({ providers: [codex], activeId: 'x', cards: waiting, statusOf: () => 'signIn' }))?.kind).toBe('codex_cli')
    expect(stepOf(phrase({ cards: cards({ detected: withCli('claude_cli') }) }))?.kind).toBe('claude_cli')
  })

  it('offers a connected provider before a new one', () => {
    expect(phrase({ providers: [own], cards: cards({ detected: withCli('claude_cli') }) })).toMatchObject({ state: 'ready', row: 'own:c', provider: own })
  })

  it('is looking, then offline, with nothing found', () => {
    expect(phrase({ looking: true, cards: cards({ detected: null, looking: true }) }).state).toBe('looking')
    expect(phrase()).toMatchObject({ state: 'offline', row: null })
  })
})

describe('switching to offline', () => {
  it('frees what the same provider held and keeps the learner’s own arrangement', () => {
    expect(offlinePatch({ strong: 'a', cheap: 'a', vision: null })).toEqual({ cheap: null, strong: null })
    expect(offlinePatch({ strong: 'b', cheap: 'a', vision: 'a' })).toEqual({ cheap: null, vision: null })
    expect(stillBound({ strong: 'b', cheap: null, vision: 'b' })).toEqual(['b'])
    expect(stillBound({ strong: 'b', cheap: 'a', vision: null })).toEqual([])
  })
})
