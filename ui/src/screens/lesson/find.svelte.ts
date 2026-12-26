// State and DOM coordination for Find in topic (V7, variant C):
// - caches indexed blocks per message element for fast keystrokes (< 50 ms on 200 messages)
// - observes live message mutations throttled to at most 4 rescans per second
// - highlights matches through the CSS Custom Highlight API, or outlines the current message when unavailable
// - reuses LessonPage.holdPosition so found matches stay put while drawings above grow
import { tick, untrack } from 'svelte'
import { restoreFocus } from '../../lib/ui/focus'
import {
  findInBlocks,
  normalizeQuery,
  readMessageBlocks,
  rectOfRange,
  type FindHit,
  type IndexedBlock,
} from './find-text'
import type { LessonPage } from './lesson-page.svelte'
import type { ChatMessage } from './state.svelte'

/** Maximum rescan frequency during streaming replies (~4 per second). */
const RESCAN_MS = 250

export interface QuestionEntry {
  readonly id: string
  readonly number: number
  readonly text: string
}

interface HitIdentity {
  messageId: string
  blockIndex: number
  rawStart: number
  ordinalInMessage: number
}

function supportsHighlights(): boolean {
  return typeof CSS !== 'undefined' && 'highlights' in CSS && typeof Highlight === 'function'
}

export class TopicFind {
  readonly #page: LessonPage

  open = $state(false)
  query = $state('')
  folded = $state(false)
  hits = $state.raw<FindHit[]>([])
  cur = $state(-1)
  currentQuestion = $state(0)
  input: HTMLInputElement | undefined = $state()

  /** Learner questions in the current thread, numbered 1..N. */
  readonly questions: QuestionEntry[] = $derived.by(() => {
    const msgs = this.#page.thread?.messages ?? []
    const out: QuestionEntry[] = []
    for (const m of msgs) {
      if (m.role !== 'learner') continue
      const text = (m.text || m.attachment?.label || m.attachment?.text || '').replace(/\s+/g, ' ').trim()
      out.push({ id: m.id, number: out.length + 1, text })
    }
    return out
  })

  readonly normalized = $derived(normalizeQuery(this.query))
  readonly typed = $derived(this.normalized.length > 0)
  readonly counter = $derived(
    !this.typed ? '' : this.hits.length > 0 ? `${this.cur + 1} / ${this.hits.length}` : '0',
  )

  #savedScroll: number | null = null
  #savedFocus: Element | null = null
  /** The view followed the end of the conversation when the search was opened. */
  #followed = false
  /** The message at the top of the view then, and how far from it: the way back. */
  #anchor: { el: HTMLElement; top: number } | null = null
  /** The message the search has moved the conversation to. */
  #visited: string | null = null
  #outlined: HTMLElement | null = null
  #cache = new WeakMap<Element, { qNum: number; blocks: IndexedBlock[] }>()
  #observer: MutationObserver | null = null
  #rescanTimer: ReturnType<typeof setTimeout> | undefined
  #lastScan = 0

  constructor(page: LessonPage) {
    this.#page = page
    this.#effects()
  }

  #effects() {
    // Leaving the topic or unmounting clears highlights and resets state without scrolling the next topic.
    $effect(() => {
      void this.#page.thread?.id
      return () => this.#teardown()
    })

    // Observe the conversation log while Find is open so streaming/finished/redrawn replies stay current.
    $effect(() => {
      if (!this.open) {
        this.#stopObserving()
        return
      }
      const feed = this.#page.feed
      if (!feed || typeof MutationObserver === 'undefined') return
      const log = feed.querySelector('[data-testid="lesson-log"]') ?? feed
      const observer = new MutationObserver((records) => {
        for (const rec of records) {
          const target = rec.target instanceof Element ? rec.target : rec.target.parentElement
          const msg = target?.closest('[data-message-id]')
          if (msg) this.#cache.delete(msg)
        }
        this.#scheduleRescan()
      })
      observer.observe(log, { childList: true, subtree: true, characterData: true })
      this.#observer = observer
      return () => this.#stopObserving()
    })

    // When a reply finishes or a message is sent while Find is open, ensure a final rescan runs.
    $effect(() => {
      if (!this.open) return
      const phase = this.#page.talk.phase
      const count = this.#page.thread?.messages.length ?? 0
      void phase
      void count
      untrack(() => this.#scheduleRescan())
    })
  }

  /** Opens the search bar (or selects the text if already open). */
  openPanel() {
    if (!this.#page.thread?.messages.length) return
    if (this.open) {
      this.selectInput()
      return
    }
    if (this.#page.narrow.current) this.#page.notesOpen = false
    this.#begin()
    this.folded = false
    this.#updateCurrentQuestion()
    this.#scan(true)
    void tick().then(() => this.selectInput())
  }

  /** Opens Find with a pre-filled phrase (from Notes "Find in conversation") and jumps to the first match. */
  openWith(phrase: string) {
    if (!this.#page.thread?.messages.length) return
    if (this.#page.narrow.current) this.#page.notesOpen = false
    if (this.open) this.#finishPortionsQuietly()
    else this.#begin()
    this.query = phrase
    this.#updateCurrentQuestion()
    this.#scan(false)
    if (this.hits.length > 0) {
      this.cur = 0
      this.folded = true
      this.#goToCurrent()
    } else {
      this.cur = -1
      this.folded = false
      this.#paint()
    }
    void tick().then(() => this.input?.focus({ preventScroll: true }))
  }

  /** Remembers the way back and starts reading the conversation afresh: it changed while closed. */
  #begin() {
    const { feed, scroll } = this.#page
    this.#cache = new WeakMap()
    this.#savedFocus = document.activeElement
    this.#followed = scroll.pinned
    this.#visited = null
    this.#finishPortionsQuietly()
    this.#savedScroll = feed?.scrollTop ?? null
    this.#anchor = null
    if (feed) {
      const top = feed.getBoundingClientRect().top
      const el = Array.from(feed.querySelectorAll<HTMLElement>('[data-message-id]')).find((m) => m.getBoundingClientRect().bottom > top)
      if (el) this.#anchor = { el, top: el.getBoundingClientRect().top }
    }
    this.open = true
  }

  /** Back to where the search was opened; a conversation it did not move is left alone. */
  #goBack() {
    const { feed, scroll, thread, portions } = this.#page
    this.#page.releaseHold()
    if (!this.#visited || !feed || !thread) return
    if (this.#followed) {
      scroll.toEnd()
      return
    }
    const anchor = this.#anchor
    scroll.release()
    if (anchor?.el.isConnected) scroll.readFrom(feed.scrollTop + anchor.el.getBoundingClientRect().top - anchor.top)
    else if (this.#savedScroll !== null) scroll.readFrom(this.#savedScroll)
    thread.scroll = portions.place(thread, feed)
  }

  selectInput() {
    const el = this.input
    if (!el) return
    el.focus({ preventScroll: true })
    el.select()
  }

  setQuery(value: string) {
    this.query = value
    this.folded = false
    // Typing does not move the feed: the place of the former words is let go.
    this.#page.releaseHold()
    if (!this.typed) {
      this.#updateCurrentQuestion()
      this.hits = []
      this.cur = -1
      this.#paint()
      return
    }
    this.#finishPortionsQuietly()
    this.#scan(true)
  }

  unfold() {
    if (this.folded) this.folded = false
  }

  /** Enter in the field: first press folds and jumps to current match; later presses walk round the ends. */
  enterFromInput(reverse: boolean) {
    if (!this.hits.length) return
    if (!this.folded) {
      this.folded = true
      this.#goToCurrent()
    } else {
      this.step(reverse ? -1 : 1)
    }
  }

  step(delta: number) {
    if (!this.hits.length) return
    this.folded = true
    this.cur = (this.cur + delta + this.hits.length) % this.hits.length
    this.#goToCurrent()
    this.input?.focus({ preventScroll: true })
  }

  chooseHit(index: number) {
    if (index < 0 || index >= this.hits.length) return
    this.cur = index
    this.folded = true
    this.#goToCurrent()
    this.input?.focus({ preventScroll: true })
  }

  chooseQuestion(messageId: string) {
    this.#reset()
    void this.#page.goToMessage(messageId)
  }

  /** Closes Find. `restore`: true on Esc (returns scroll & focus); false on Cross (stays & focuses message/composer). */
  close(restore: boolean) {
    if (!this.open) return
    const savedFocus = this.#savedFocus
    const targetMsgId = restore ? null : this.#visited

    if (restore) this.#goBack()
    this.#reset()

    if (restore) {
      void tick().then(() => {
        if (savedFocus instanceof HTMLElement && savedFocus.isConnected && !savedFocus.closest('[inert]')) {
          restoreFocus(savedFocus)
        } else {
          this.#page.composerInput?.focus({ preventScroll: true })
        }
      })
      return
    }

    void tick().then(() => {
      if (targetMsgId && this.#page.column) {
        const el = Array.from(this.#page.column.querySelectorAll<HTMLElement>('[data-message-id]')).find(
          (node) => node.dataset.messageId === targetMsgId,
        )
        if (el) {
          if (!el.hasAttribute('tabindex')) el.setAttribute('tabindex', '-1')
          el.focus({ preventScroll: true })
          return
        }
      }
      this.#page.composerInput?.focus({ preventScroll: true })
    })
  }

  /** Finishes loading older portions while keeping the current viewport pixels in place. */
  #finishPortionsQuietly() {
    const thread = this.#page.thread
    const feed = this.#page.feed
    if (!thread || !feed || this.#page.portions.left(thread) === 0) return
    const prevTop = feed.scrollTop
    const place = this.#page.portions.place(thread, feed)
    this.#page.portions.finish(thread)
    this.#page.portions.goTo(thread, feed, place)
    this.#page.scroll.shifted(feed.scrollTop - prevTop)
  }

  #collectBlocks(): IndexedBlock[] {
    const feed = this.#page.feed
    const thread = this.#page.thread
    if (!feed || !thread) return []
    const roleById = new Map<string, ChatMessage['role']>()
    for (const m of thread.messages) roleById.set(m.id, m.role)

    const log = feed.querySelector('[data-testid="lesson-log"]') ?? feed
    const elements = log.querySelectorAll<HTMLElement>('[data-message-id]')
    const blocks: IndexedBlock[] = []
    let qNum = 0
    for (let i = 0; i < elements.length; i++) {
      const el = elements[i]
      const id = el.dataset.messageId
      if (!id) continue
      const isQ = roleById.get(id) === 'learner'
      if (isQ) qNum++
      const cached = this.#cache.get(el)
      if (cached && cached.qNum === qNum) {
        for (let j = 0; j < cached.blocks.length; j++) blocks.push(cached.blocks[j])
      } else {
        const read = readMessageBlocks(el, id, qNum, isQ)
        this.#cache.set(el, { qNum, blocks: read })
        for (let j = 0; j < read.length; j++) blocks.push(read[j])
      }
    }
    return blocks
  }

  #scan(pickFromOpenPlace: boolean) {
    this.#lastScan = performance.now()
    const needle = this.normalized
    if (!needle) {
      this.hits = []
      this.cur = -1
      this.#paint()
      return
    }
    const found = findInBlocks(this.#collectBlocks(), needle)
    this.hits = found
    if (!found.length) {
      this.cur = -1
      this.#paint()
      return
    }
    if (pickFromOpenPlace) {
      this.cur = this.#firstAtOrAfterOpen(found)
    } else if (this.cur < 0 || this.cur >= found.length) {
      this.cur = 0
    }
    this.#paint()
  }

  #firstAtOrAfterOpen(hits: readonly FindHit[]): number {
    const feed = this.#page.feed
    if (!feed) return 0
    const back = this.#savedScroll ?? feed.scrollTop
    const anchorTop = feed.getBoundingClientRect().top + (back - feed.scrollTop)
    for (let i = 0; i < hits.length; i++) {
      const rect = rectOfRange(hits[i].range)
      if (rect && rect.top >= anchorTop) return i
    }
    return 0
  }

  #scheduleRescan() {
    if (!this.open) return
    const now = performance.now()
    const elapsed = now - this.#lastScan
    if (elapsed >= RESCAN_MS) {
      clearTimeout(this.#rescanTimer)
      this.#rescanTimer = undefined
      this.#rescanLive()
    } else if (!this.#rescanTimer) {
      this.#rescanTimer = setTimeout(() => {
        this.#rescanTimer = undefined
        if (this.open) this.#rescanLive()
      }, RESCAN_MS - elapsed)
    }
  }

  /** Re-runs search on live DOM changes without moving the feed or losing the current match. */
  #rescanLive() {
    if (!this.open) return
    this.#lastScan = performance.now()
    if (!this.typed) {
      this.#updateCurrentQuestion()
      return
    }
    const prev = this.#identityOf(this.cur)
    const found = findInBlocks(this.#collectBlocks(), this.normalized)
    this.hits = found
    if (!found.length) {
      this.cur = -1
      this.#paint()
      return
    }
    if (prev) {
      const exact = found.findIndex(
        (h) => h.messageId === prev.messageId && h.blockIndex === prev.blockIndex && h.rawStart === prev.rawStart,
      )
      if (exact >= 0) {
        this.cur = exact
      } else {
        let nth = 0
        let fallback = -1
        for (let i = 0; i < found.length; i++) {
          if (found[i].messageId !== prev.messageId) continue
          fallback = i
          if (nth === prev.ordinalInMessage) break
          nth++
        }
        this.cur = fallback >= 0 ? fallback : Math.min(Math.max(0, this.cur), found.length - 1)
      }
    } else {
      this.cur = this.#firstAtOrAfterOpen(found)
    }
    this.#paint()
  }

  #identityOf(index: number): HitIdentity | null {
    const hit = this.hits[index]
    if (!hit) return null
    let ordinal = 0
    for (let i = 0; i < index; i++) {
      if (this.hits[i].messageId === hit.messageId) ordinal++
    }
    return {
      messageId: hit.messageId,
      blockIndex: hit.blockIndex,
      rawStart: hit.rawStart,
      ordinalInMessage: ordinal,
    }
  }

  #goToCurrent() {
    const hit = this.hits[this.cur]
    this.#paint()
    if (!hit) return
    this.#visited = hit.messageId
    this.#page.holdPosition(
      () => {
        // The match as it is now: a running reply is read again and its places change.
        const now = this.hits[this.cur]
        if (!now) return null
        const rect = rectOfRange(now.range)
        // Its text has just changed: the next reading, within a moment, finds it again.
        if (!rect) return undefined
        return rect.height > 0 || rect.width > 0 ? rect.top : null
      },
      (h) => h * 0.38,
    )
  }

  #updateCurrentQuestion() {
    const feed = this.#page.feed
    const qs = this.questions
    if (!feed || !qs.length) {
      this.currentQuestion = 0
      return
    }
    if (feed.scrollTop + feed.clientHeight >= feed.scrollHeight - 4) {
      this.currentQuestion = qs.length - 1
      return
    }
    const threshold = feed.getBoundingClientRect().top + 90
    const log = feed.querySelector('[data-testid="lesson-log"]') ?? feed
    const byId = new Map<string, HTMLElement>()
    for (const el of log.querySelectorAll<HTMLElement>('[data-message-id]')) {
      const id = el.dataset.messageId
      if (id) byId.set(id, el)
    }
    let at = 0
    for (let i = 0; i < qs.length; i++) {
      const el = byId.get(qs[i].id)
      if (el && el.getBoundingClientRect().top <= threshold) at = i
    }
    this.currentQuestion = at
  }

  #paint() {
    this.#clearOutline()
    if (supportsHighlights()) {
      if (!this.hits.length) {
        CSS.highlights.delete('find')
        CSS.highlights.delete('now')
        return
      }
      const rest = new Highlight()
      for (let i = 0; i < this.hits.length; i++) {
        if (i !== this.cur) rest.add(this.hits[i].range)
      }
      CSS.highlights.set('find', rest)
      const current = this.hits[this.cur]
      if (current) CSS.highlights.set('now', new Highlight(current.range))
      else CSS.highlights.delete('now')
      return
    }
    const current = this.hits[this.cur]
    if (!current || !this.#page.column) return
    const target = Array.from(this.#page.column.querySelectorAll<HTMLElement>('[data-message-id]')).find(
      (el) => el.dataset.messageId === current.messageId,
    )
    if (target) {
      target.dataset.findCurrent = 'true'
      this.#outlined = target
    }
  }

  #clearOutline() {
    if (this.#outlined) {
      delete this.#outlined.dataset.findCurrent
      this.#outlined = null
    }
  }

  #resetVisuals() {
    clearTimeout(this.#rescanTimer)
    this.#rescanTimer = undefined
    this.#clearOutline()
    if (supportsHighlights()) {
      CSS.highlights.delete('find')
      CSS.highlights.delete('now')
    }
  }

  #stopObserving() {
    this.#observer?.disconnect()
    this.#observer = null
  }

  #teardown() {
    this.#stopObserving()
    this.#reset()
  }

  #reset() {
    this.#resetVisuals()
    this.#cache = new WeakMap()
    this.open = false
    this.query = ''
    this.hits = []
    this.cur = -1
    this.folded = false
    this.#savedScroll = null
    this.#savedFocus = null
    this.#anchor = null
    this.#visited = null
  }
}
