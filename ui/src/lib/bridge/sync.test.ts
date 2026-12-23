// The sync bridge and store with a recorded `invoke`: command names, request shapes, and what
// happens to the state on a refusal.
import { describe, expect, it, vi } from 'vitest'
import { Sync } from '../data/sync.svelte'
import type { Invoke } from './native'
import { createSyncPort, type SyncConfig, type SyncNotice, type SyncStatus } from './sync'

const off: SyncStatus = { state: 'off', code: null, last_synced_utc: null, waiting_out: 0, waiting_in: 0, stopped: [] }
const idle: SyncStatus = { ...off, state: 'idle', last_synced_utc: 5 }
const config: SyncConfig = { configured: false, endpoint: '', bucket: '', region: '', remembered: false, keyring_available: true }
const access = { endpoint: 'https://s.test', bucket: 'b', region: 'auto', access_key_id: 'id', secret_access_key: 'secret' }

function setup(reply: Record<string, () => unknown>) {
  const calls: { cmd: string; args?: Record<string, unknown> }[] = []
  let notify: (n: SyncNotice) => void = () => {}
  const invoke = (async (cmd: string, args?: Record<string, unknown>) => {
    calls.push(args ? { cmd, args } : { cmd })
    return reply[cmd]?.()
  }) as Invoke
  const port = createSyncPort(invoke, (on) => {
    notify = on
    return 'channel'
  })
  return { calls, port, tell: (n: SyncNotice) => notify(n) }
}

describe('the sync bridge', () => {
  it('names one command per call and passes requests whole', async () => {
    const { calls, port } = setup({})
    const save = { ...access, passphrase: 'long enough', create: true, remember: false }
    await port.config()
    await port.test(access)
    await port.save(save)
    await port.now()
    await port.status()
    await port.disconnect()
    await port.watch(() => {})
    expect(calls).toEqual([
      { cmd: 'sync_config_get' },
      { cmd: 'sync_test', args: { request: access } },
      { cmd: 'sync_config_save', args: { request: save } },
      { cmd: 'sync_now' },
      { cmd: 'sync_status' },
      { cmd: 'sync_disconnect' },
      { cmd: 'sync_watch', args: { onEvent: 'channel' } },
    ])
  })

  it('shows the status it is told and hands on what a run changed', async () => {
    const { port, tell } = setup({})
    const s = new Sync(port)
    const applied = vi.fn()
    await s.start(applied)
    tell({ event: 'status', data: idle })
    expect(s.status).toEqual(idle)
    const data = { threads: ['t'], notes: [], reviews: false, settings: false, all: false }
    tell({ event: 'applied', data })
    expect(applied).toHaveBeenCalledExactlyOnceWith(data)
  })

  it('keeps the state when connecting is refused, and reads it again after a refused disconnect', async () => {
    const refusal = { code: 'sync', message: 'refused', retryable: false, detail: { reason: 'wrong_passphrase' } }
    const { port, calls } = setup({
      sync_config_get: () => config,
      sync_status: () => off,
      sync_config_save: () => Promise.reject(refusal),
      sync_disconnect: () => Promise.reject(refusal),
    })
    const s = new Sync(port)
    await s.load()
    await expect(s.connect({ ...access, passphrase: 'x', create: false, remember: false })).rejects.toMatchObject({ code: 'sync' })
    expect([s.status, s.config]).toEqual([off, config])
    calls.length = 0
    await expect(s.disconnect()).rejects.toMatchObject({ code: 'sync' })
    expect(calls.map((c) => c.cmd)).toEqual(['sync_disconnect', 'sync_config_get'])
  })
})
