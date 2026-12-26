// Connect card flow: which local offers appear, and how saving, testing, sign-in, removal and
// detection failures move the card's states. A fake port stands in for the desktop host.
import { describe, expect, it } from 'vitest'
import { PortError } from '../../lib/bridge/port'
import type {
  DetectedCli,
  DetectedLocal,
  ProviderKind,
  ProviderSave,
  ProviderView,
  TutorConfig,
  TutorPort,
} from '../../lib/bridge/tutor'
import { ConnectFlow, offersOf, type Offer } from './connect.svelte'

function config(providers: ProviderView[] = []): TutorConfig {
  return {
    providers,
    slots: { strong: null, cheap: null, vision: null },
    active: null,
    keyring: { available: false, enabled: false },
    kinds: [
      { kind: 'claude_cli', offered: true, needs_key: false, default_endpoint: '', sign_in: 'claude login' },
      { kind: 'codex_cli', offered: true, needs_key: false, default_endpoint: '', sign_in: 'codex login' },
      { kind: 'gemini_cli', offered: true, needs_key: false, default_endpoint: '', sign_in: 'gemini auth' },
      { kind: 'ollama', offered: true, needs_key: false, default_endpoint: 'http://127.0.0.1:11434' },
    ],
    price_table_date: '',
  }
}

const cli = (kind: ProviderKind, path: string | null, version_ok = true): DetectedCli => ({
  kind,
  program: kind,
  path,
  version_ok,
})

const local = (clis: DetectedCli[] = [], ollama: DetectedLocal['ollama'] = null): DetectedLocal => ({ clis, ollama })

const offerOf = (kind: ProviderKind, endpoint = '', models: string[] = []): Offer => ({ kind, endpoint, models })

function savedView(r: ProviderSave): ProviderView {
  return {
    id: r.id,
    kind: r.kind,
    label: r.label,
    endpoint: r.endpoint,
    model: r.model,
    needs_key: false,
    has_key: false,
    key_persistent: false,
  }
}

interface FakeOpts {
  detect?: () => Promise<DetectedLocal>
  save?: (r: ProviderSave) => Promise<ProviderView>
  test?: (r: { id: string }) => Promise<{ code: string }>
  remove?: (r: { id: string }) => Promise<void>
  config?: TutorConfig
}

function fake(opts: FakeOpts = {}) {
  const state = {
    calls: [] as string[],
    saves: [] as ProviderSave[],
    tested: [] as string[],
    removed: [] as string[],
    config: opts.config ?? config(),
    refreshes: 0,
  }
  const port = {
    host: 'native',
    detectLocal: async () => {
      state.calls.push('detect')
      return (opts.detect ?? (async () => local()))()
    },
    providerSave: async (r: ProviderSave) => {
      state.calls.push('save')
      state.saves.push(r)
      return (opts.save ?? (async (req: ProviderSave) => savedView(req)))(r)
    },
    test: async (r: { id: string }) => {
      state.calls.push('test')
      state.tested.push(r.id)
      return (opts.test ?? (async () => ({ code: 'ok' })))(r)
    },
    providerRemove: async (r: { id: string }) => {
      state.calls.push('remove')
      state.removed.push(r.id)
      await (opts.remove ?? (async () => undefined))(r)
    },
  } as unknown as TutorPort
  const flow = new ConnectFlow(
    () => port,
    async () => {
      state.refreshes += 1
      return state.config
    },
  )
  return { flow, port, state }
}

function deferred<T>() {
  let resolve!: (value: T) => void
  let reject!: (reason: unknown) => void
  const promise = new Promise<T>((res, rej) => {
    resolve = res
    reject = rej
  })
  return { promise, resolve, reject }
}

describe('local offers on Start', () => {
  it('lists Claude Code, Codex, Gemini CLI, then Ollama as the host reported them', () => {
    const detected = local(
      [
        cli('gemini_cli', '/usr/bin/gemini'),
        cli('custom_cli', '/usr/bin/custom'),
        cli('codex_cli', '/usr/bin/codex', false),
        cli('claude_cli', '/usr/bin/claude'),
      ],
      { endpoint: 'http://127.0.0.1:11434', models: ['qwen3', 'llama3'] },
    )
    expect(offersOf(detected)).toEqual([
      offerOf('claude_cli'),
      offerOf('gemini_cli'),
      { kind: 'ollama', endpoint: 'http://127.0.0.1:11434', models: ['qwen3', 'llama3'] },
    ])
  })

  it('offers OpenCode only with the models one of which has to answer', () => {
    const opencode = { ...cli('opencode_cli', '/usr/bin/opencode'), models: ['a/x', 'a/y'] }
    expect(offersOf(local([opencode]))).toEqual([{ kind: 'opencode_cli', endpoint: '', models: ['a/x', 'a/y'] }])
    expect(offersOf(local([cli('opencode_cli', '/usr/bin/opencode')]))).toEqual([])
  })

  it('skips CLIs without a path and offers Ollama even without models', () => {
    const detected = local([cli('claude_cli', null), cli('codex_cli', '/usr/bin/codex')], {
      endpoint: 'http://127.0.0.1:11434',
      models: [],
    })
    expect(offersOf(detected)).toEqual([offerOf('codex_cli'), offerOf('ollama', 'http://127.0.0.1:11434', [])])
    expect(offersOf(null)).toEqual([])
    expect(offersOf(local())).toEqual([])
  })
})

describe('ConnectFlow', () => {
  it('connects a CLI in one click: saves, tests, refreshes config and reports done', async () => {
    const { flow, state } = fake({ detect: async () => local([cli('claude_cli', '/usr/bin/claude')]) })
    await flow.detect()
    expect(flow.detection.state).toBe('found')
    const offer = flow.detection.state === 'found' ? flow.detection.offers[0] : offerOf('claude_cli')
    await flow.connect(offer)
    expect(state.calls).toEqual(['detect', 'save', 'test'])
    const save = state.saves[0]
    expect(save.id).toMatch(/^p-[a-z0-9]+$/)
    expect(save).toMatchObject({ kind: 'claude_cli', label: 'Claude Code CLI', endpoint: '', model: '' })
    expect(state.tested).toEqual([save.id])
    expect(state.removed).toEqual([])
    expect(state.refreshes).toBe(1)
    expect(flow.connection).toEqual({ state: 'done', label: 'Claude Code CLI' })
  })

  it('connects Ollama with the detected endpoint and the chosen model', async () => {
    const { flow, state } = fake()
    const offer: Offer = { kind: 'ollama', endpoint: 'http://127.0.0.1:11434', models: ['qwen3', 'llama3'] }
    await flow.connect(offer, 'llama3')
    expect(state.saves[0]).toMatchObject({
      kind: 'ollama',
      label: 'Ollama',
      endpoint: 'http://127.0.0.1:11434',
      model: 'llama3',
    })
    expect(flow.connection).toEqual({ state: 'done', label: 'Ollama' })
  })

  it('shows the sign-in command, keeps the provider and rechecks it', async () => {
    let code = 'cli_not_authenticated'
    const { flow, state } = fake({ test: async () => ({ code }) })
    await flow.connect(offerOf('claude_cli'))
    const id = state.saves[0].id
    expect(flow.connection).toEqual({ state: 'signIn', kind: 'claude_cli', command: 'claude login', providerId: id })
    expect(state.removed).toEqual([])

    code = 'ok'
    await flow.recheck()
    expect(state.tested).toEqual([id, id])
    expect(state.removed).toEqual([])
    expect(flow.connection).toEqual({ state: 'done', label: 'Claude Code CLI' })
  })

  it('tells every test result, so the sidebar can say that a sign-in is needed', async () => {
    const { port } = fake({ test: async () => ({ code: 'cli_not_authenticated' }) })
    const told: [string, string][] = []
    const flow = new ConnectFlow(() => port, async () => config(), (id, code) => told.push([id, code]))
    await flow.connect(offerOf('claude_cli'))
    expect(told).toEqual([[expect.stringMatching(/^p-/), 'cli_not_authenticated']])
  })

  it('removes the provider when the test fails for a reason other than sign-in', async () => {
    const { flow, state } = fake({ test: async () => ({ code: 'cli_failed' }) })
    await flow.connect(offerOf('codex_cli'))
    const id = state.saves[0].id
    expect(state.removed).toEqual([id])
    expect(flow.connection).toEqual({ state: 'error', code: 'cli_failed' })
  })

  it('reports a refused save without testing or removing anything', async () => {
    const refused = new PortError({ code: 'invalid', message: 'bad kind', retryable: false })
    const { flow, state } = fake({ save: async () => Promise.reject(refused) })
    await flow.connect(offerOf('claude_cli'))
    expect(flow.connection).toEqual({ state: 'error', code: 'invalid' })
    expect(state.tested).toEqual([])
    expect(state.removed).toEqual([])
  })

  it('never starts two connections at once', async () => {
    const gate = deferred<ProviderView>()
    let saves = 0
    const { flow, state } = fake({
      save: async (r) => {
        saves += 1
        if (saves === 1) return gate.promise
        return savedView(r)
      },
    })
    const first = flow.connect(offerOf('claude_cli'))
    expect(flow.connection).toEqual({ state: 'connecting', kind: 'claude_cli' })
    await flow.connect(offerOf('codex_cli'))
    await flow.recheck()
    expect(state.saves).toHaveLength(1)
    gate.resolve(savedView(state.saves[0]))
    await first
    expect(flow.connection).toEqual({ state: 'done', label: 'Claude Code CLI' })
  })

  it('reports a failed detection and a detection with nothing found', async () => {
    const failed = fake({ detect: async () => Promise.reject(new Error('offline')) })
    await failed.flow.detect()
    expect(failed.flow.detection).toEqual({ state: 'failed' })

    const nothing = fake({ detect: async () => local() })
    await nothing.flow.detect()
    expect(nothing.flow.detection).toEqual({ state: 'none' })
  })

  it('keeps the card state after it is gone, but still reads the settings again', async () => {
    const gate = deferred<{ code: string }>()
    const { flow, state } = fake({ test: async () => gate.promise })
    const running = flow.connect(offerOf('gemini_cli'))
    await Promise.resolve()
    expect(flow.connection).toEqual({ state: 'connecting', kind: 'gemini_cli' })
    flow.dispose()
    gate.resolve({ code: 'ok' })
    await running
    expect(flow.connection).toEqual({ state: 'connecting', kind: 'gemini_cli' })
    expect(state.refreshes).toBe(1)
  })

  it('removes a provider that cannot answer even when the card is already gone', async () => {
    const gate = deferred<{ code: string }>()
    const { flow, state } = fake({ test: async () => gate.promise })
    const running = flow.connect(offerOf('codex_cli'))
    flow.dispose()
    gate.resolve({ code: 'cli_failed' })
    await running
    expect(state.removed).toEqual([state.saves[0].id])
    expect(state.refreshes).toBe(1)
  })
})

describe('ConnectFlow with activate (Settings)', () => {
  function withActive(opts: FakeOpts = {}, activate?: () => Promise<void>) {
    const base = fake(opts)
    const activated: string[] = []
    ;(base.port as unknown as { activeSet: TutorPort['activeSet'] }).activeSet = async (r) => {
      base.state.calls.push('active')
      activated.push(r.provider_id)
      await activate?.()
      return { strong: r.provider_id, cheap: r.provider_id, vision: null }
    }
    const flow = new ConnectFlow(
      () => base.port,
      async () => base.state.config,
      () => {},
      { activate: true },
    )
    return { flow, state: base.state, activated }
  }

  it('makes the tested provider active, also when others exist', async () => {
    const other = savedView({ id: 'p-old', kind: 'ollama', label: 'Ollama', endpoint: '', model: '' })
    const { flow, state, activated } = withActive({ config: config([other]) })
    await flow.connect(offerOf('claude_cli'))
    expect(state.calls).toEqual(['save', 'test', 'active'])
    expect(activated).toEqual([state.saves[0].id])
    expect(flow.connection).toEqual({ state: 'done', label: 'Claude Code CLI' })
  })

  it('activates only after a passed test: sign-in first, then the recheck activates', async () => {
    let code = 'cli_not_authenticated'
    const { flow, activated } = withActive({ test: async () => ({ code }) })
    await flow.connect(offerOf('codex_cli'))
    expect(activated).toEqual([])
    code = 'ok'
    await flow.recheck()
    expect(activated).toHaveLength(1)
  })

  it('never activates a provider whose test failed', async () => {
    const { flow, state, activated } = withActive({ test: async () => ({ code: 'cli_failed' }) })
    await flow.connect(offerOf('codex_cli'))
    expect(activated).toEqual([])
    expect(state.removed).toEqual([state.saves[0].id])
  })

  it('keeps the tested provider and reports the reason when activating is refused', async () => {
    const refused = new PortError({ code: 'invalid', message: 'no', retryable: false })
    const { flow, state } = withActive({}, async () => Promise.reject(refused))
    await flow.connect(offerOf('claude_cli'))
    expect(state.removed).toEqual([])
    expect(flow.connection).toEqual({ state: 'error', code: 'invalid' })
  })

  it('reset forgets a sign-in, so the card can connect again', async () => {
    const { flow, state } = withActive({ test: async () => ({ code: 'cli_not_authenticated' }) })
    await flow.connect(offerOf('claude_cli'))
    await flow.connect(offerOf('claude_cli'))
    expect(state.saves).toHaveLength(1)
    flow.reset()
    expect(flow.connection).toEqual({ state: 'idle' })
    await flow.connect(offerOf('claude_cli'))
    expect(state.saves).toHaveLength(2)
  })
})
