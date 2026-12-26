// The cards: status and next step per program, one click to connect, and never a second
// profile of a program that is connected.
import { describe, expect, it } from 'vitest'
import type { DetectedLocal, ProviderView, TutorPort } from '../../../lib/bridge/tutor'
import { cardsOf, DetectedCards, type CardsInput } from './detected.svelte'
import { fakeHost, refusal, view } from './fake-port.fixture'

const OLLAMA = 'http://127.0.0.1:11434'
const detected: DetectedLocal = {
  clis: [
    { kind: 'claude_cli', program: 'claude', path: '/usr/bin/claude', version_ok: true },
    { kind: 'codex_cli', program: 'codex', path: '/usr/bin/codex', version_ok: false },
    { kind: 'gemini_cli', program: 'gemini', path: null, version_ok: false },
  ],
  ollama: { endpoint: OLLAMA, models: ['qwen3', 'llama3'] },
}

const input = (over: Partial<CardsInput> = {}): CardsInput => ({
  detected,
  looking: false,
  providers: [],
  activeId: null,
  signedOut: () => false,
  ollamaDefault: OLLAMA,
  ...over,
})
const brief = (s: CardsInput) => cardsOf(s).map((c) => [c.kind, c.status, c.action])

describe('detected cards', () => {
  it('are always the same, with a status and at most one next step', () => {
    expect(brief(input())).toEqual([
      ['claude_cli', 'ready', 'connect'],
      ['codex_cli', 'broken', 'none'],
      ['gemini_cli', 'missing', 'none'],
      ['opencode_cli', 'missing', 'none'],
      ['ollama', 'ready', 'connect'],
    ])
    expect(brief(input({ detected: null, looking: true })).map((c) => c[1])).toEqual(Array(5).fill('looking'))
    expect(brief(input({ detected: null })).map((c) => c.slice(1))[0]).toEqual(['unknown', 'none'])
  })

  it('offer no connection to an Ollama without models', () => {
    const none = { ...detected, ollama: { endpoint: OLLAMA, models: [] } }
    expect(brief(input({ detected: none }))[4]).toEqual(['ollama', 'ready', 'none'])
  })

  it('offer OpenCode only with a model that may answer', () => {
    const opencode = (models?: string[]) => ({
      ...detected,
      clis: [{ kind: 'opencode_cli' as const, program: 'opencode', path: '/usr/bin/opencode', version_ok: true, models }],
    })
    expect(brief(input({ detected: opencode() }))[3]).toEqual(['opencode_cli', 'ready', 'none'])
    const card = cardsOf(input({ detected: opencode(['a/x', 'a/y']) }))[3]
    expect([card.action, card.models]).toEqual(['connect', ['a/x', 'a/y']])
  })

  it('show a connected program as active or usable, and ask for a sign-in after a test', () => {
    const claude = view({ id: 'a', kind: 'claude_cli' })
    const ollama = view({ id: 'o', kind: 'ollama', endpoint: `${OLLAMA}/` })
    const s = input({ providers: [claude, ollama], activeId: 'o' })
    expect(brief(s)[0]).toEqual(['claude_cli', 'ready', 'use'])
    expect(brief(s)[4]).toEqual(['ollama', 'ready', 'active'])
    expect(brief({ ...s, signedOut: (p: ProviderView) => p.id === 'a' })[0]).toEqual(['claude_cli', 'signIn', 'signIn'])
  })

  it('ask for a sign-in of a program that was never connected, when the host knows it is missing', () => {
    const programs = [{ kind: 'claude_cli' as const, code: 'cli_not_authenticated', plan: null, off: false }]
    expect(brief(input({ programs }))[0]).toEqual(['claude_cli', 'signIn', 'signIn'])
  })

  it('treat an Ollama at another address as another provider', () => {
    const other = view({ id: 'o', kind: 'ollama', endpoint: 'http://127.0.0.1:9999' })
    expect(brief(input({ providers: [other] }))[4]).toEqual(['ollama', 'ready', 'connect'])
  })
})

function setup(providers: ProviderView[] = []) {
  const fake = fakeHost(providers)
  const activated: string[] = []
  const port = Object.assign(fake.port, {
    detectLocal: async () => detected,
    activeSet: async (r: { provider_id: string }) => {
      activated.push(r.provider_id)
      return { strong: r.provider_id, cheap: r.provider_id, vision: null }
    },
  }) as TutorPort
  const signedOut = new Set<string>()
  const looks: string[] = []
  const cards = new DetectedCards({
    port: () => port,
    refresh: fake.host.refresh,
    config: async () => null,
    tested: (id, code) => void (code === 'cli_not_authenticated' ? signedOut.add(id) : signedOut.delete(id)),
    look: async () => looks.shift() ?? 'unavailable',
    setActive: async (id) => {
      await port.activeSet({ provider_id: id })
    },
  })
  const list = () =>
    cardsOf(
      input({
        detected: cards.detected,
        providers: fake.state.providers,
        activeId: activated.at(-1) ?? null,
        signedOut: (p) => signedOut.has(p.id),
      }),
    )
  return { ...fake, cards, list, activated, looks }
}

describe('a program that connects itself', () => {
  it('is looked at again, and says why it is not connected', async () => {
    const { cards, looks } = setup()
    const card = cardsOf(input({ programs: [{ kind: 'claude_cli', code: 'cli_not_authenticated', plan: null, off: false }] }))[0]
    looks.push('cli_not_authenticated', 'ok')
    await cards.recheck(card)
    expect(cards.problem('claude_cli')).toBe('cli_not_authenticated')
    await cards.recheck(card)
    expect([cards.problem('claude_cli'), cards.busy('claude_cli')]).toEqual([null, false])
  })
})

describe('DetectedCards', () => {
  it('connects in one click, makes it active and never saves a second profile', async () => {
    const { cards, list, state, activated } = setup()
    await cards.detect()
    expect(await cards.connect(list()[0])).toBe(true)
    expect(activated).toEqual([state.saves[0].id])
    expect(list()[0].action).toBe('active')
    expect(await cards.connect(list()[0])).toBe(false)
    expect(state.saves).toHaveLength(1)
  })

  it('sends the chosen Ollama model and endpoint', async () => {
    const { cards, list, state } = setup()
    await cards.detect()
    cards.choice.ollama = 'llama3'
    await cards.connect(list()[4])
    expect(state.saves[0]).toMatchObject({ kind: 'ollama', endpoint: OLLAMA, model: 'llama3' })
  })

  it('a failed test leaves no profile and says why on that card only', async () => {
    const { cards, list, state } = setup()
    await cards.detect()
    state.code = 'cli_failed'
    expect(await cards.connect(list()[0])).toBe(false)
    expect(state.providers).toEqual([])
    expect(cards.problem('claude_cli')).toBe('cli_failed')
    expect(cards.problem('ollama')).toBeNull()
  })

  it('sign-in: check again says it is still needed, then finishes and activates; other cards stay free', async () => {
    const { cards, list, state, activated } = setup()
    await cards.detect()
    state.code = 'cli_not_authenticated'
    await cards.connect(list()[0])
    expect(list()[0].action).toBe('signIn')
    expect(cards.busy('ollama')).toBe(false)
    expect(await cards.recheck(list()[0])).toBe(false)
    expect(cards.problem('claude_cli')).toBe('cli_not_authenticated')
    state.code = 'ok'
    expect(await cards.recheck(list()[0])).toBe(true)
    expect(activated).toHaveLength(1)
    expect(state.saves).toHaveLength(1)
  })

  it('checking a provider from an earlier visit only tests it, and never removes it', async () => {
    const claude = view({ id: 'a', kind: 'claude_cli' })
    const { cards, list, state } = setup([claude])
    await cards.detect()
    state.code = 'cli_failed'
    expect(await cards.recheck(list()[0])).toBe(false)
    expect(state.calls).toEqual(['test'])
    expect(cards.problem('claude_cli')).toBe('cli_failed')
    expect(cards.busy('claude_cli')).toBe(false)
  })

  it('"Use" activates the connected profile and reports a refusal', async () => {
    const claude = view({ id: 'a', kind: 'claude_cli' })
    const ok = setup([claude])
    await ok.cards.detect()
    expect(await ok.cards.use(ok.list()[0])).toBe(true)
    expect(ok.activated).toEqual(['a'])
    const bad = setup([claude])
    Object.assign(bad.port, { activeSet: async () => Promise.reject(refusal('invalid')) })
    await bad.cards.detect()
    expect(await bad.cards.use(bad.list()[0])).toBe(false)
    expect(bad.cards.problem('claude_cli')).toBe('invalid')
  })

  it('a failed look keeps what was found and can be repeated', async () => {
    const { cards, port } = setup()
    await cards.detect()
    Object.assign(port, { detectLocal: async () => Promise.reject(new Error('gone')) })
    await cards.detect()
    expect([cards.failed, cards.looking, cards.detected]).toEqual([true, false, detected])
    Object.assign(port, { detectLocal: async () => detected })
    await cards.detect()
    expect(cards.failed).toBe(false)
  })
})
