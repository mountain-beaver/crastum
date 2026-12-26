// A long conversation: its end first, the rest in portions, and the learner's place kept.
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { Portions, questionsOf } from './portions.svelte'
import type { ChatMessage, LessonThread } from './state.svelte'

const HEIGHT = 100.4
const VIEW = 500

const message = (i: number): ChatMessage => ({ id: `m${i}`, role: i % 2 ? 'tutor' : 'learner', text: `text ${i}` })
const thread = (n: number, topic: string | null = null) =>
  ({ id: `t${n}`, topic, messages: Array.from({ length: n }, (_, i) => message(i)) }) as unknown as LessonThread

/** A feed whose content is as high as the messages that are on the page; it scrolls by whole pixels. */
function feedOf(portions: Portions, th: LessonThread) {
  let top = 0
  const height = () => (th.messages.length - portions.left(th)) * HEIGHT
  const last = { getBoundingClientRect: () => ({ bottom: height() - top }) }
  return {
    isConnected: true,
    firstElementChild: { lastElementChild: last },
    getBoundingClientRect: () => ({ top: 0 }),
    get scrollTop() {
      return top
    },
    set scrollTop(v: number) {
      top = Math.trunc(Math.max(0, Math.min(v, height() - VIEW)))
    },
    /** The number of the message at the top edge, with its fraction. */
    get reading() {
      return portions.left(th) + top / HEIGHT
    },
  }
}
const asFeed = (feed: ReturnType<typeof feedOf>) => feed as unknown as HTMLElement

let queue: (() => void)[]
const portion = () => queue.splice(0).forEach((run) => run())

beforeEach(() => {
  queue = []
  vi.stubGlobal('requestAnimationFrame', (cb: () => void) => queue.push(cb))
  vi.stubGlobal('window', { setTimeout: (cb: () => void) => (cb(), 1) })
})
afterEach(() => vi.unstubAllGlobals())

describe('Portions', () => {
  it('starts with the last messages and ends with all of them', () => {
    const portions = new Portions()
    const th = thread(200)
    const feed = feedOf(portions, th)
    expect(portions.left(th)).toBe(192)
    portions.fill(th, asFeed(feed))
    expect(portions.left(th)).toBe(192)
    let rounds = 0
    while (queue.length) {
      portion()
      rounds++
    }
    expect(portions.left(th)).toBe(0)
    expect(rounds).toBe(48)
  })

  it('leaves the words under the eyes where they are while older ones arrive', () => {
    const portions = new Portions()
    const th = thread(400)
    const feed = feedOf(portions, th)
    feed.scrollTop = 200
    const reading = feed.reading
    portions.fill(th, asFeed(feed))
    while (queue.length) {
      portion()
      expect(Math.abs(feed.reading - reading) * HEIGHT).toBeLessThan(2)
    }
    expect(feed.scrollTop).toBeGreaterThan(39000)
  })

  it('goes with the learner who scrolls meanwhile', () => {
    const portions = new Portions()
    const th = thread(100)
    const feed = feedOf(portions, th)
    feed.scrollTop = 300
    portions.fill(th, asFeed(feed))
    portion()
    feed.scrollTop -= 150
    const reading = feed.reading
    while (queue.length) portion()
    expect(Math.abs(feed.reading - reading) * HEIGHT).toBeLessThan(2)
  })

  it.each([0.4, 0.9])('comes back to the same words of a topic opened again (at %d of it)', (part) => {
    const th = thread(120)
    const before = new Portions()
    const old = feedOf(before, th)
    before.fill(th, asFeed(old))
    while (queue.length) portion()
    old.scrollTop = 120 * HEIGHT * part
    const place = before.place(th, asFeed(old))

    const portions = new Portions()
    const feed = feedOf(portions, th)
    portions.goTo(th, asFeed(feed), place)
    expect(Math.abs(feed.reading - old.reading) * HEIGHT).toBeLessThan(2)
    // Only what the place needs came at once.
    expect(portions.left(th)).toBeGreaterThan(120 * part - 12)
    portions.fill(th, asFeed(feed))
    while (queue.length) portion()
    expect(Math.abs(feed.reading - old.reading) * HEIGHT).toBeLessThan(2)
  })

  it('stops when another topic is opened, and starts that one at its end', () => {
    const portions = new Portions()
    const [a, b] = [thread(60), thread(80)]
    portions.fill(a, asFeed(feedOf(portions, a)))
    portion()
    portions.fill(b, asFeed(feedOf(portions, b)))
    expect(portions.left(b)).toBe(72)
    portion()
    expect(portions.left(b)).toBe(68)
    expect(portions.left(a)).toBe(52)
  })

  it('brings everything at once when a new question needs its place', () => {
    const portions = new Portions()
    const th = thread(60)
    portions.fill(th, asFeed(feedOf(portions, th)))
    portions.finish()
    expect(portions.left(th)).toBe(0)
    portion()
    expect(queue).toHaveLength(0)
  })

  it('keeps a message that arrives meanwhile on the page', () => {
    const portions = new Portions()
    const th = thread(60)
    portions.fill(th, asFeed(feedOf(portions, th)))
    th.messages.push(message(60))
    expect(portions.left(th)).toBe(52)
  })

  it('leaves a built-in topic whole, with its place counted from the top', () => {
    const portions = new Portions()
    const th = thread(60, 'sine')
    const feed = feedOf(portions, th)
    expect(portions.left(th)).toBe(0)
    portions.goTo(th, asFeed(feed), 700)
    expect(feed.scrollTop).toBe(700)
    expect(portions.place(th, asFeed(feed))).toBe(700)
  })
})

it('finds the question of every reply in one pass', () => {
  const list = [message(1), message(0), message(3), { ...message(5), id: 'again' }, message(2), message(7)]
  const asked = questionsOf(list)
  expect(list.map((m) => asked.get(m.id)?.id)).toEqual([undefined, undefined, 'm0', 'm0', 'm0', 'm2'])
})
