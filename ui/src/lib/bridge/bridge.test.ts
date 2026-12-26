import { describe, expect, it, vi } from 'vitest'
import { BridgeError, connectBridge, type CoreBridge, type CoreSource } from '.'

function fakeBridge(source: CoreSource): CoreBridge {
  return { source, sineHeight: async () => 1 }
}

describe('connectBridge (explicit host, no silent fallback)', () => {
  it('desktop build without the native bridge fails with bridge_missing and loads nothing', async () => {
    const create = vi.fn(async () => fakeBridge('native'))
    const err = await connectBridge('desktop', { hasNativeBridge: () => false, createHostBridge: create }).catch(
      (e: unknown) => e,
    )
    expect(err).toBeInstanceOf(BridgeError)
    expect((err as BridgeError).code).toBe('bridge_missing')
    expect(create).not.toHaveBeenCalled()
  })

  it('web build inside the desktop app fails with wrong_build', async () => {
    const create = vi.fn(async () => fakeBridge('wasm'))
    await expect(connectBridge('web', { hasNativeBridge: () => true, createHostBridge: create })).rejects.toMatchObject({
      code: 'wrong_build',
    })
    expect(create).not.toHaveBeenCalled()
  })

  it('rejects a bridge whose source does not match the host', async () => {
    await expect(
      connectBridge('desktop', { hasNativeBridge: () => true, createHostBridge: async () => fakeBridge('wasm') }),
    ).rejects.toMatchObject({ code: 'wrong_build' })
  })

  it('connects the matching bridge', async () => {
    const native = await connectBridge('desktop', {
      hasNativeBridge: () => true,
      createHostBridge: async () => fakeBridge('native'),
    })
    expect(native.source).toBe('native')
    const web = await connectBridge('web', { hasNativeBridge: () => false, createHostBridge: async () => fakeBridge('wasm') })
    expect(web.source).toBe('wasm')
  })
})
