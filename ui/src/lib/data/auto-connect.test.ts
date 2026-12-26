import { describe, expect, it } from 'vitest'
import type { ConnectFound, ProgramState, ProviderKind, ProviderView } from '../bridge/tutor'
import { AutoConnect, EVERY_MS, SOON_MS } from './auto-connect.svelte'
import type { ModelStatus } from './tutor.svelte'

const program = (kind: ProviderKind, code: string): ProgramState => ({ kind, code, plan: null, off: false })
const profile = (id: string, kind: ProviderKind, has_key = false) => ({ id, kind, has_key }) as ProviderView

function rig(replies: (ConnectFound | Error)[], status: Record<string, ModelStatus> = {}) {
  const log: string[] = []
  const providers: ProviderView[] = []
  let now = 0
  let asked = 0
  const auto = new AutoConnect({
    port: () => ({
      connectFound: async () => {
        const r = replies[Math.min(asked++, replies.length - 1)]
        if (r instanceof Error) throw r
        for (const id of r.connected) providers.push(profile(id, id === 'p-claude' ? 'claude_cli' : 'codex_cli'))
        return r
      },
    }),
    providers: () => providers,
    statusOf: (p) => status[p.id] ?? 'ready',
    refresh: async () => void log.push('refresh'),
    tested: (id, code) => log.push(`${id} ${code}`),
    say: (kinds) => log.push(`said ${kinds.join(' ')}`),
    now: () => now,
  })
  const win = new EventTarget() as EventTarget & { document: EventTarget & { visibilityState: string } }
  win.document = Object.assign(new EventTarget(), { visibilityState: 'visible' })
  return { auto, log, providers, win: win as unknown as Window, asked: () => asked, pass: (ms: number) => (now += ms) }
}

const settle = () => new Promise((r) => setTimeout(r))

describe('programs that connect themselves', () => {
  it('reads the settings again and says what was connected, once', async () => {
    const both = [program('claude_cli', 'ok'), program('codex_cli', 'ok')]
    const r = rig([{ connected: ['p-claude', 'p-codex'], programs: both }, { connected: [], programs: both }])
    expect(r.auto.looked).toBe(false)
    await r.auto.look()
    await r.auto.look()
    expect(r.log).toEqual(['refresh', 'said claude_cli codex_cli'])
    expect(r.auto.looked).toBe(true)
  })

  it('ends the wait when the host refuses', async () => {
    const r = rig([new Error('no')])
    await r.auto.look()
    expect([r.auto.looked, r.auto.programs, r.log]).toEqual([true, [], []])
  })

  it('marks a connected program as signed out and clears only that mark', async () => {
    const status: Record<string, ModelStatus> = { a: 'ready', b: 'signIn', c: 'failed' }
    const r = rig([{ connected: [], programs: [program('claude_cli', 'cli_not_authenticated'), program('codex_cli', 'ok')] }], status)
    r.providers.push(profile('a', 'claude_cli'), profile('b', 'codex_cli'), profile('c', 'codex_cli'), profile('k', 'claude_cli', true))
    await r.auto.look()
    expect(r.log).toEqual(['a cli_not_authenticated', 'b ok'])
  })

  it('asks on the way back: soon while a sign-in is missing, else after minutes', async () => {
    const r = rig([
      { connected: [], programs: [program('claude_cli', 'cli_not_authenticated')] },
      { connected: [], programs: [program('claude_cli', 'ok')] },
    ])
    const stop = r.auto.start(r.win)
    await settle()
    const back = async (ms: number) => {
      r.pass(ms)
      r.win.dispatchEvent(new Event('focus'))
      await settle()
      return r.asked()
    }
    expect(await back(SOON_MS - 1)).toBe(1)
    expect(await back(1)).toBe(2)
    expect(await back(SOON_MS)).toBe(2)
    expect(await back(EVERY_MS)).toBe(3)
    stop()
    expect(await back(EVERY_MS)).toBe(3)
  })
})
