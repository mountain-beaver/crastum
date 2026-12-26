// Keeps the end of the feed in view while a reply streams, without fighting a learner who
// scrolled up. Own scrolls are recognised by the position this class wrote, not by a timer.
import { prefersReducedMotion } from '../../lib/ui/motion'

/** Within this distance from the end the feed is pinned and follows growth. */
const PIN_PX = 48
/** Tolerance for the position written by this class versus the rounded scrollTop browsers report. */
const OWN_EPS = 1

function maxGap(feed: HTMLElement) {
  return feed.scrollHeight - feed.clientHeight - feed.scrollTop
}

export class AutoScroll {
  /** The end is in view, or the view follows it. */
  pinned = $state(true)

  more = $state(false)
  #readingAt: number | null = null

  #feed: HTMLElement | null = null
  #attached = false
  #observer: ResizeObserver | null = null
  #raf = 0
  #smooth = false
  /** Last scrollTop seen, to tell an upward move from content resizing. */
  #lastTop = 0
  /** Position this class wrote last; a scroll event at this position is our own. */
  #lastWritten = 0

  /** Connects to the scroll container and its content; returns the cleanup. */
  attach(feed: HTMLElement, content: HTMLElement): () => void {
    // Without ResizeObserver there is nothing to follow; keep the stub's no-op behaviour.
    if (typeof ResizeObserver === 'undefined') return () => undefined
    if (this.#feed) this.#detach(this.#feed)

    this.#readingAt = null
    this.more = maxGap(feed) > OWN_EPS
    this.#feed = feed
    this.#attached = true
    this.#smooth = false

    const top = feed.scrollTop
    const max = Math.max(0, feed.scrollHeight - feed.clientHeight)
    this.pinned = max - top <= PIN_PX
    this.#lastTop = top
    this.#lastWritten = top

    feed.addEventListener('scroll', this.#onScroll, { passive: true })
    feed.addEventListener('wheel', this.#onWheel, { passive: true })
    feed.addEventListener('touchmove', this.#onUnpin, { passive: true })
    feed.addEventListener('keydown', this.#onKey, { passive: true })
    feed.addEventListener('pointerdown', this.#onPointerDown, { passive: true })
    feed.addEventListener('mousedown', this.#onPointerDown, { passive: true })

    const observer = new ResizeObserver(this.#onResize)
    observer.observe(content)
    observer.observe(feed)
    this.#observer = observer

    return () => this.#detach(feed)
  }

  /** A short reply can still be at the bottom. Only a deliberate scroll resumes following. */
  readFrom(top: number) {
    this.#unpin()
    const feed = this.#feed
    if (!feed) return
    this.#readingAt = Math.max(0, Math.min(top, feed.scrollHeight - feed.clientHeight))
    this.#setTop(feed, this.#readingAt)
    this.more = maxGap(feed) > OWN_EPS
  }

  /** To the end, and follow it from now on. */
  toEnd(opts: { smooth?: boolean } = {}): void {
    this.#readingAt = null
    this.pinned = true
    this.#cancelFrame()
    const feed = this.#feed
    if (!feed) return
    // Read everything before the write below.
    const top = feed.scrollTop
    const max = Math.max(0, feed.scrollHeight - feed.clientHeight)
    const height = feed.clientHeight
    const distance = max - top
    const smooth =
      !!opts.smooth &&
      distance > 0 &&
      distance < 2 * height &&
      !prefersReducedMotion() &&
      typeof feed.scrollTo === 'function'
    if (smooth) {
      this.#smooth = true
      this.#lastTop = max
      this.#lastWritten = max
      feed.scrollTo({ top: max, behavior: 'smooth' })
    } else {
      this.#smooth = false
      this.#setTop(feed, max)
    }
  }

  /** Stop following (a stored position is restored). */
  release(): void {
    this.#unpin()
  }

  #onResize = () => {
    const feed = this.#feed
    if (!feed) return
    if (!this.pinned) this.more = maxGap(feed) > OWN_EPS
    if (!this.#attached) return
    if (this.#smooth) this.#schedule()
    // The observer runs after layout and before paint: a new line is in view in the very frame it
    // appears in. A frame later it would first be painted below the edge.
    else if (this.pinned) this.#setTop(feed, Math.max(0, feed.scrollHeight - feed.clientHeight))
  }

  #onScroll = () => {
    const feed = this.#feed
    if (!feed) return
    const top = feed.scrollTop
    const max = Math.max(0, feed.scrollHeight - feed.clientHeight)
    const gap = max - top
    this.more = gap > OWN_EPS
    if (this.#readingAt !== null && Math.abs(top - this.#readingAt) <= OWN_EPS) return
    this.#readingAt = null
    const own = Math.abs(top - this.#lastWritten) <= OWN_EPS

    if (this.#smooth) {
      if (gap <= OWN_EPS) this.#smooth = false
      if (gap <= PIN_PX) this.pinned = true
      this.#lastTop = top
      return
    }

    // Pinned again at the very end, or on the way down near it. A small step up near the end is
    // the learner leaving: a trackpad scrolls a few pixels at a time.
    if (gap <= OWN_EPS || (gap <= PIN_PX && top > this.#lastTop)) {
      this.pinned = true
    } else if (top < this.#lastTop && !own) {
      // Shrinking content cannot get here: clamping puts the view at the end.
      this.#unpin()
    }
    this.#lastTop = top
  }

  /** Content that came in above moved the view by `by`: that was not the learner going down. */
  shifted(by: number) {
    this.#lastTop += by
    this.#lastWritten += by
  }

  #onWheel = (e: Event) => {
    if ((e as WheelEvent).deltaY < 0) this.#unpin()
  }

  #onUnpin = () => this.#unpin()

  #onKey = (e: Event) => {
    const key = (e as KeyboardEvent).key
    if (key === 'PageUp' || key === 'ArrowUp' || key === 'Home') this.#unpin()
  }

  #onPointerDown = (e: Event) => {
    const feed = this.#feed
    // A press on the scrollbar targets the feed beyond its inner width; the empty margin beside
    // the column targets the feed too, but moves nothing.
    if (feed && e.target === feed && (e as MouseEvent).offsetX >= feed.clientWidth) this.#unpin()
  }

  #schedule() {
    if (!this.#attached || this.#raf || typeof requestAnimationFrame !== 'function') return
    this.#raf = requestAnimationFrame(this.#frame)
  }

  #frame = () => {
    this.#raf = 0
    const feed = this.#feed
    if (!this.#attached || !feed || !this.#smooth) return
    // Read first: one snapshot per frame, and no read after the write below.
    const top = feed.scrollTop
    const max = Math.max(0, feed.scrollHeight - feed.clientHeight)
    const height = feed.clientHeight

    const distance = max - top
    if (prefersReducedMotion() || distance >= 2 * height || typeof feed.scrollTo !== 'function') {
      this.#smooth = false
      this.#setTop(feed, max)
    } else {
      this.#lastTop = max
      this.#lastWritten = max
      feed.scrollTo({ top: max, behavior: 'smooth' })
    }
  }

  #setTop(feed: HTMLElement, top: number) {
    feed.scrollTop = top
    this.#lastTop = top
    this.#lastWritten = top
  }

  #unpin() {
    this.pinned = false
    this.#smooth = false
    this.#cancelFrame()
  }

  #cancelFrame() {
    if (this.#raf && typeof cancelAnimationFrame === 'function') cancelAnimationFrame(this.#raf)
    this.#raf = 0
  }

  #detach(feed: HTMLElement) {
    this.#observer?.disconnect()
    this.#observer = null
    feed.removeEventListener('scroll', this.#onScroll)
    feed.removeEventListener('wheel', this.#onWheel)
    feed.removeEventListener('touchmove', this.#onUnpin)
    feed.removeEventListener('keydown', this.#onKey)
    feed.removeEventListener('pointerdown', this.#onPointerDown)
    feed.removeEventListener('mousedown', this.#onPointerDown)
    this.#cancelFrame()
    if (this.#feed === feed) {
      this.#feed = null
      this.#attached = false
      this.#smooth = false
    }
  }
}
