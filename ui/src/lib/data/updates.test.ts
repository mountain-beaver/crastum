import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { createAppHost, type AppHost, type UpdateStatus } from '../bridge/app-host'
import { toast } from '../ui/toast.svelte'
import { FIRST_CHECK_MS, Updates } from './updates.svelte'

const newer: UpdateStatus = { status: 'available', version: '0.2.0', url: 'https://github.com/x' }
const quiet: UpdateStatus = { status: 'unknown', version: null, url: null }

function host(reply: () => Promise<UpdateStatus>, over: Partial<AppHost> = {}): AppHost {
  return { updateCheck: vi.fn(reply), updatesOn: async () => true, setUpdatesOn: async () => {}, diagnosticsExport: async () => null, ...over }
}

describe('the release check', () => {
  beforeEach(() => vi.useFakeTimers())
  afterEach(() => {
    vi.useRealTimers()
    vi.restoreAllMocks()
  })

  it('asks once after the start and speaks only about a newer version', async () => {
    const show = vi.spyOn(toast, 'show')
    for (const [reply, said] of [
      [async () => quiet, 0],
      [() => Promise.reject(new Error('no such command')), 0],
      [async () => newer, 1],
    ] as const) {
      show.mockClear()
      const h = host(reply)
      new Updates(h).start()
      expect(h.updateCheck).not.toHaveBeenCalled()
      await vi.advanceTimersByTimeAsync(FIRST_CHECK_MS)
      expect(h.updateCheck).toHaveBeenCalledExactlyOnceWith(false)
      expect(show).toHaveBeenCalledTimes(said)
    }
  })

  it('keeps the switch where it was when the setting cannot be saved', async () => {
    const u = new Updates(host(async () => quiet, { setUpdatesOn: () => Promise.reject(new Error('locked')) }))
    await u.load()
    await u.set(false)
    expect(u.on).toBe(true)
  })

  it('names the host commands and stores only the off state', async () => {
    const calls: unknown[] = []
    const h = createAppHost((async (cmd: string, args?: unknown) => {
      calls.push([cmd, args])
      return cmd === 'ui_state_load' ? { 'atlas.updates.check': 'off' } : null
    }) as never)
    expect(await h.updatesOn()).toBe(false)
    await h.setUpdatesOn(true)
    await h.setUpdatesOn(false)
    await h.updateCheck(true)
    await h.diagnosticsExport()
    expect(calls).toEqual([
      ['ui_state_load', undefined],
      ['ui_state_put', { request: { key: 'atlas.updates.check', value: null } }],
      ['ui_state_put', { request: { key: 'atlas.updates.check', value: 'off' } }],
      ['update_check', { request: { force: true } }],
      ['diagnostics_export', undefined],
    ])
  })
})
