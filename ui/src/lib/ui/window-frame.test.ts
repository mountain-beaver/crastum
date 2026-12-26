import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

const frame = { startDragging: vi.fn(async () => {}), toggleMaximize: vi.fn(async () => {}) }
vi.mock('@tauri-apps/api/window', () => ({ getCurrentWindow: () => frame }))

/** An element that is, or is not, inside a control. The tests run without a DOM. */
class FakeElement {
  constructor(readonly control: boolean) {}
  closest() {
    return this.control ? this : null
  }
}
const title = new FakeElement(false)
const button = new FakeElement(true)

async function bar(own: boolean) {
  vi.resetModules()
  vi.stubGlobal('Element', FakeElement)
  vi.stubGlobal('window', { __CRASTUM_OWN_FRAME__: own })
  const { windowHandle } = await import('./window-frame')
  const heard = new Map<string, (e: unknown) => void>()
  const el = { addEventListener: (type: string, fn: (e: unknown) => void) => heard.set(type, fn), removeEventListener: (type: string) => heard.delete(type) }
  const stop = windowHandle(el as unknown as HTMLElement)
  const fire = (type: string, target: FakeElement, x = 0) =>
    heard.get(type)?.({ target, clientX: x, clientY: 0, button: 0, buttons: 1, pointerType: 'mouse' })
  return { fire, stop, heard }
}

describe('the handle of a window without a system bar', () => {
  beforeEach(() => vi.clearAllMocks())
  afterEach(() => vi.unstubAllGlobals())

  it('moves the window once the pointer has moved, not on the press', async () => {
    const { fire } = await bar(true)
    fire('pointerdown', title, 10)
    fire('pointermove', title, 12)
    expect(frame.startDragging).not.toHaveBeenCalled()
    fire('pointermove', title, 20)
    fire('pointermove', title, 30)
    expect(frame.startDragging).toHaveBeenCalledTimes(1)
  })
  it('maximizes on a double click and leaves the buttons alone', async () => {
    const { fire } = await bar(true)
    fire('dblclick', title)
    fire('dblclick', button)
    fire('pointerdown', button, 10)
    fire('pointermove', button, 40)
    expect(frame.toggleMaximize).toHaveBeenCalledTimes(1)
    expect(frame.startDragging).not.toHaveBeenCalled()
  })
  it('lets go when the bar leaves, and does nothing where the system draws the bar', async () => {
    const own = await bar(true)
    own.stop?.()
    expect(own.heard.size).toBe(0)
    expect((await bar(false)).heard.size).toBe(0)
  })
})
