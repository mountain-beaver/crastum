// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

let frames: FrameRequestCallback[] = []
let tasks: (() => void)[] = []
let ends: number[] = []
let calm = false
let hidden = false
let mod: typeof import('./frames')

class Channel {
  port1 = { onmessage: () => {} }
  port2 = { postMessage: () => void tasks.push(() => this.port1.onmessage()) }
}

/** One frame of the window: the tasks that wait, then the callbacks of the page. */
function turn(ms = 6) {
  vi.advanceTimersByTime(ms)
  for (const task of tasks.splice(0)) task()
  for (const frame of frames.splice(0)) frame(performance.now())
}
const pixel = () => document.body.querySelector<HTMLElement>('body > div')
/** Whether the pixel changes between frames, that is whether more than the window's own pace is asked for. */
function driven() {
  const before = pixel()?.style.width
  turn()
  return pixel()?.style.width !== before
}
const act = (type: string, init: MouseEventInit = {}) => document.body.dispatchEvent(new MouseEvent(type, { bubbles: true, ...init }))

async function start(flag: boolean | undefined) {
  vi.resetModules()
  window.__CRASTUM_DRIVE_FRAMES__ = flag
  mod = await import('./frames')
  mod.driveFrames()
}

describe('the frames of the Linux window', () => {
  // The module listens on the document for the life of the page: each test gets its own listeners.
  let heard: [string, EventListenerOrEventListenerObject][]
  beforeEach(() => {
    ;[frames, tasks, ends, heard, calm, hidden] = [[], [], [], [], false, false]
    vi.useFakeTimers({ toFake: ['performance'] })
    vi.stubGlobal('MessageChannel', Channel)
    vi.stubGlobal('requestAnimationFrame', (f: FrameRequestCallback) => frames.push(f))
    vi.stubGlobal('matchMedia', () => ({ get matches() { return calm } }))
    document.getAnimations = () => ends.map((endTime) => ({ playState: 'running', effect: { getComputedTiming: () => ({ endTime }) } }) as unknown as Animation)
    Object.defineProperty(document, 'hidden', { configurable: true, get: () => hidden })
    const add = document.addEventListener.bind(document)
    vi.spyOn(document, 'addEventListener').mockImplementation((type: string, fn: EventListenerOrEventListenerObject, o?: boolean | AddEventListenerOptions) => {
      heard.push([type, fn])
      add(type, fn, o)
    })
  })
  afterEach(() => {
    for (const [type, fn] of heard) document.removeEventListener(type, fn, true)
    document.body.replaceChildren()
    vi.restoreAllMocks()
    vi.unstubAllGlobals()
    vi.useRealTimers()
  })

  it('leaves every other system alone', async () => {
    const before = requestAnimationFrame
    await start(undefined)
    expect(pixel()).toBeNull()
    expect(heard).toEqual([])
    expect(requestAnimationFrame).toBe(before)
  })

  it('drives a transition to its end and then stops', async () => {
    await start(true)
    expect(driven()).toBe(false)
    ends = [300]
    act('transitionrun')
    for (let i = 0; i < 100; i++) expect(driven()).toBe(true)
    ends = []
    for (let i = 0; i < 30; i++) turn()
    expect(driven()).toBe(false)
    expect([tasks.length, frames.length]).toEqual([0, 0])
  })

  it('changes the pixel once per frame, however often something asks', async () => {
    await start(true)
    for (let i = 0; i < 20; i++) act('scroll')
    expect(tasks.length).toBe(1)
    turn()
    act('scroll')
    expect(tasks.length + frames.length).toBe(1)
  })

  it('does not count a pulse without an end', async () => {
    await start(true)
    ends = [Infinity]
    act('animationstart')
    for (let i = 0; i < 30; i++) turn()
    expect(driven()).toBe(false)
  })

  it('follows a drag, not a pointer that only passes', async () => {
    await start(true)
    act('pointermove')
    expect(driven()).toBe(false)
    act('pointermove', { buttons: 1 })
    expect(driven()).toBe(true)
  })

  it('drives a loop of frames, but not one frame and not an ornament', async () => {
    await start(true)
    requestAnimationFrame(() => {})
    turn()
    expect(driven()).toBe(false)
    const ornament = () => void mod.ornamentFrame(ornament)
    ornament()
    for (let i = 0; i < 5; i++) expect(driven()).toBe(false)
    const loop = () => void requestAnimationFrame(loop)
    loop()
    turn()
    for (let i = 0; i < 100; i++) expect(driven()).toBe(true)
  })

  it.each([
    ['the page is hidden', () => (hidden = true)],
    ['motion is reduced', () => (calm = true)],
    ['nobody has touched anything for long', () => vi.advanceTimersByTime(30_001)],
  ])('stops when %s', async (_, cause) => {
    await start(true)
    const loop = () => void requestAnimationFrame(loop)
    loop()
    turn()
    expect(driven()).toBe(true)
    cause()
    turn()
    expect(driven()).toBe(false)
  })

  it('sits in the middle of the window, near to what moves', async () => {
    await start(true)
    expect([pixel()!.style.top, pixel()!.style.left]).toEqual(['50%', '50%'])
  })

  it('rests when frames are slower than the window itself, and tries again later', async () => {
    await start(true)
    const loop = () => void requestAnimationFrame(loop)
    loop()
    turn()
    // One slow frame is no reason to stop.
    turn(40)
    expect(driven()).toBe(true)
    for (let i = 0; i < 8; i++) turn(40)
    expect(driven()).toBe(false)
    for (let i = 0; i < 100; i++) turn(20)
    expect(driven()).toBe(true)
  })

  it('shows nothing: no colour, no place in the layout, no name', async () => {
    await start(true)
    const style = pixel()!.style
    expect([style.position, style.pointerEvents, style.background, pixel()!.getAttribute('aria-hidden')]).toEqual(['fixed', 'none', '', 'true'])
  })
})
