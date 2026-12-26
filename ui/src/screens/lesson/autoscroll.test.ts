// AutoScroll: follows streaming growth without jitter, yields to the learner's scroll, and
// tells its own writes apart from the learner's by position.
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { AutoScroll } from './autoscroll.svelte'

class FakeContent extends EventTarget {}

class FakeFeed extends EventTarget {
  scrollHeight = 800
  clientHeight = 400
  clientWidth = 600
  writes = 0
  reads = 0
  ops: string[] = []
  added: { type: string; passive: boolean | undefined }[] = []
  scrollToCalls: ScrollToOptions[] = []
  #top = 0

  get scrollTop(): number {
    this.reads++
    this.ops.push('read')
    return this.#top
  }

  set scrollTop(v: number) {
    this.writes++
    this.ops.push('write')
    this.#top = v
  }

  scrollTo(opts: ScrollToOptions) {
    this.scrollToCalls.push(opts)
    if (opts.behavior !== 'smooth' && typeof opts.top === 'number') this.#top = opts.top
  }

  resetOps() {
    this.writes = 0
    this.reads = 0
    this.ops = []
  }

  override addEventListener(
    type: string,
    listener: EventListenerOrEventListenerObject | null,
    options?: boolean | AddEventListenerOptions,
  ) {
    this.added.push({ type, passive: typeof options === 'object' && options !== null ? options.passive : undefined })
    super.addEventListener(type, listener, options)
  }
}

class FakeResizeObserver {
  static all: FakeResizeObserver[] = []
  observed: unknown[] = []
  disconnected = false
  #cb: ResizeObserverCallback

  constructor(cb: ResizeObserverCallback) {
    this.#cb = cb
    FakeResizeObserver.all.push(this)
  }

  observe(el: Element) {
    this.observed.push(el)
  }

  unobserve() {}

  disconnect() {
    this.disconnected = true
  }

  trigger() {
    this.#cb([], this as unknown as ResizeObserver)
  }
}

let frames: Map<number, FrameRequestCallback>
let nextFrameId: number

function stepFrame(time = 0): boolean {
  const first = frames.entries().next()
  if (first.done) return false
  const [id, cb] = first.value
  frames.delete(id)
  cb(time)
  return true
}

function fire(target: EventTarget, type: string, props: Record<string, unknown> = {}) {
  const e = new Event(type)
  Object.assign(e, props)
  target.dispatchEvent(e)
}

/** Puts the feed at its end before attaching, so the view starts pinned. */
function setupAtEnd() {
  const feed = new FakeFeed()
  feed.scrollTop = 400
  const content = new FakeContent()
  const scroll = new AutoScroll()
  const cleanup = scroll.attach(feed as unknown as HTMLElement, content as unknown as HTMLElement)
  const observer = FakeResizeObserver.all[FakeResizeObserver.all.length - 1]
  feed.resetOps()
  return { feed, content, scroll, cleanup, observer }
}

beforeEach(() => {
  FakeResizeObserver.all = []
  frames = new Map()
  nextFrameId = 1
  vi.stubGlobal('ResizeObserver', FakeResizeObserver)
  vi.stubGlobal('requestAnimationFrame', (cb: FrameRequestCallback) => {
    const id = nextFrameId++
    frames.set(id, cb)
    return id
  })
  vi.stubGlobal('cancelAnimationFrame', (id: number) => {
    frames.delete(id)
  })
})

afterEach(() => {
  vi.unstubAllGlobals()
})

describe('AutoScroll', () => {
  it('keeps the question at the top until the reader goes to the latest word', () => {
    const { feed, scroll, observer } = setupAtEnd()
    scroll.readFrom(400)
    fire(feed, 'scroll')
    expect(scroll.more).toBe(false)
    feed.scrollHeight += 600
    observer.trigger()
    stepFrame()
    expect(feed.scrollTop).toBe(400)
    expect(scroll.more).toBe(true)
    feed.scrollTop = 1000
    fire(feed, 'scroll')
    expect(scroll.pinned).toBe(true)
    expect(scroll.more).toBe(false)
  })

  it('lets a trackpad leave the end in small steps, and pins again on the way down', () => {
    const { feed, scroll, observer } = setupAtEnd()
    for (const top of [390, 380, 370]) {
      fire(feed, 'wheel', { deltaY: -10 })
      feed.scrollTop = top
      fire(feed, 'scroll')
      expect(scroll.pinned).toBe(false)
    }
    feed.scrollHeight = 900
    observer.trigger()
    expect(stepFrame()).toBe(false)
    feed.scrollTop = 470
    fire(feed, 'scroll')
    expect(scroll.pinned).toBe(true)
  })

  it('follows growth in the frame it appears in, with one write', () => {
    const { feed, scroll, observer } = setupAtEnd()
    expect(scroll.pinned).toBe(true)

    feed.scrollHeight = 1000
    observer.trigger()

    // The observer runs before paint: no frame shows the new line below the edge.
    expect(frames.size).toBe(0)
    expect(feed.writes).toBe(1)
    expect(feed.scrollTop).toBe(600)
  })

  it('coalesces many changes during a smooth scroll into one frame', () => {
    const { feed, scroll, observer } = setupAtEnd()
    feed.scrollTop = 0
    scroll.toEnd({ smooth: true })
    for (let h = 810; h <= 1000; h += 10) {
      feed.scrollHeight = h
      observer.trigger()
    }
    expect(frames.size).toBe(1)
    stepFrame()
    expect(feed.scrollToCalls.at(-1)).toEqual({ top: 600, behavior: 'smooth' })
    expect(frames.size).toBe(0)
  })

  it('unpins at once on wheel up and ignores later growth', () => {
    const { feed, scroll, observer } = setupAtEnd()
    fire(feed, 'wheel', { deltaY: -120 })
    expect(scroll.pinned).toBe(false)

    feed.scrollHeight = 1200
    observer.trigger()
    expect(frames.size).toBe(0)
    expect(feed.scrollTop).toBe(400)
  })

  it('unpins on touchmove, navigation keys and scrollbar press', () => {
    for (const act of [
      (feed: FakeFeed) => fire(feed, 'touchmove'),
      (feed: FakeFeed) => fire(feed, 'keydown', { key: 'PageUp' }),
      (feed: FakeFeed) => fire(feed, 'keydown', { key: 'ArrowUp' }),
      (feed: FakeFeed) => fire(feed, 'keydown', { key: 'Home' }),
      (feed: FakeFeed) => fire(feed, 'pointerdown', { offsetX: 605 }),
      (feed: FakeFeed) => fire(feed, 'mousedown', { offsetX: 605 }),
    ]) {
      const { feed, scroll } = setupAtEnd()
      expect(scroll.pinned).toBe(true)
      act(feed)
      expect(scroll.pinned).toBe(false)
    }
  })

  it('keeps following after a press in the empty margin beside the column', () => {
    const { feed, scroll } = setupAtEnd()
    fire(feed, 'pointerdown', { offsetX: 20 })
    fire(feed, 'mousedown', { offsetX: 20 })
    expect(scroll.pinned).toBe(true)
  })

  it('unpins on a learner scroll upward this class did not cause', () => {
    const { feed, scroll } = setupAtEnd()
    // Content grows first; scrolling up by the learner must not be taken for our write.
    feed.scrollHeight = 1200
    feed.scrollTop = 300
    fire(feed, 'scroll')
    expect(scroll.pinned).toBe(false)
  })

  it('pins again when the learner reaches the end, then follows growth', () => {
    const { feed, scroll, observer } = setupAtEnd()
    fire(feed, 'wheel', { deltaY: -100 })
    feed.scrollHeight = 1000
    feed.scrollTop = 560
    fire(feed, 'scroll')
    expect(scroll.pinned).toBe(true)

    feed.scrollHeight = 1200
    observer.trigger()
    stepFrame()
    expect(feed.scrollTop).toBe(800)
  })

  it('does not take older messages that came in above for a step down', () => {
    const { feed, scroll } = setupAtEnd()
    fire(feed, 'wheel', { deltaY: -30 })
    feed.scrollTop = 370
    fire(feed, 'scroll')
    expect(scroll.pinned).toBe(false)
    feed.scrollHeight += 600
    feed.scrollTop += 600
    scroll.shifted(600)
    fire(feed, 'scroll')
    expect(scroll.pinned).toBe(false)
  })

  it('does not unpin when the content shrinks and clamps the view', () => {
    const { feed, scroll, observer } = setupAtEnd()
    expect(scroll.pinned).toBe(true)

    feed.scrollHeight = 700
    feed.scrollTop = 300
    fire(feed, 'scroll')
    expect(scroll.pinned).toBe(true)

    observer.trigger()
    stepFrame()
    expect(feed.scrollTop).toBe(300)
  })

  it('release unpins without moving; growth waits until the learner reaches the end', () => {
    const { feed, scroll, observer } = setupAtEnd()
    scroll.release()
    expect(scroll.pinned).toBe(false)
    expect(feed.writes).toBe(0)

    feed.scrollHeight = 1000
    observer.trigger()
    expect(frames.size).toBe(0)
    expect(feed.scrollTop).toBe(400)

    feed.scrollTop = 600
    fire(feed, 'scroll')
    expect(scroll.pinned).toBe(true)
    feed.scrollHeight = 1100
    observer.trigger()
    stepFrame()
    expect(feed.scrollTop).toBe(700)
  })

  it('toEnd pins and scrolls to the end, directly when far or reduced', () => {
    const { feed, scroll } = setupAtEnd()
    scroll.release()
    feed.scrollTop = 100
    scroll.toEnd()
    expect(scroll.pinned).toBe(true)
    expect(feed.scrollTop).toBe(400)

    // Distance under two feed heights and no reduced motion: smooth.
    feed.scrollTop = 0
    feed.scrollHeight = 1000
    scroll.toEnd({ smooth: true })
    expect(feed.scrollToCalls).toEqual([{ top: 600, behavior: 'smooth' }])

    // Distance of two feed heights or more: direct.
    feed.scrollTop = 0
    feed.scrollHeight = 2000
    scroll.toEnd({ smooth: true })
    expect(feed.scrollToCalls).toHaveLength(1)
    expect(feed.scrollTop).toBe(1600)

    // Reduced motion: direct, no smooth scroll.
    feed.scrollTop = 1500
    vi.stubGlobal('matchMedia', () => ({ matches: true }))
    scroll.toEnd({ smooth: true })
    expect(feed.scrollToCalls).toHaveLength(1)
    expect(feed.scrollTop).toBe(1600)
  })

  it('keeps ending at the end when content grows during a smooth scroll', () => {
    const { feed, scroll, observer } = setupAtEnd()
    feed.scrollTop = 0
    feed.scrollHeight = 1000
    scroll.toEnd({ smooth: true })
    expect(feed.scrollToCalls).toHaveLength(1)

    feed.scrollHeight = 1100
    observer.trigger()
    stepFrame()
    expect(feed.scrollToCalls.at(-1)).toEqual({ top: 700, behavior: 'smooth' })

    feed.scrollTop = 700
    fire(feed, 'scroll')
    expect(scroll.pinned).toBe(true)
    feed.scrollHeight = 1200
    observer.trigger()
    stepFrame()
    expect(feed.scrollTop).toBe(800)
  })

  it('attach listeners are passive and cleanup stops everything', () => {
    const { feed, scroll, observer, cleanup } = setupAtEnd()
    for (const l of feed.added) expect(l.passive, l.type).toBe(true)

    feed.scrollHeight = 1000
    scroll.toEnd({ smooth: true })
    observer.trigger()
    expect(frames.size).toBe(1)
    cleanup()
    expect(observer.disconnected).toBe(true)
    expect(frames.size).toBe(0)

    observer.trigger()
    expect(frames.size).toBe(0)
    fire(feed, 'wheel', { deltaY: -100 })
    expect(scroll.pinned).toBe(true)
    expect(feed.scrollTop).toBe(400)
  })

  it('does nothing without ResizeObserver', () => {
    vi.stubGlobal('ResizeObserver', undefined)
    const feed = new FakeFeed()
    const content = new FakeContent()
    const scroll = new AutoScroll()
    const cleanup = scroll.attach(feed as unknown as HTMLElement, content as unknown as HTMLElement)
    expect(typeof cleanup).toBe('function')
    expect(feed.added).toEqual([])
    expect(() => cleanup()).not.toThrow()
  })
})
