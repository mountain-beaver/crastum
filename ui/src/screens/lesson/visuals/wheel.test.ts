// The wheel over LessonThread: one angle for the card, its tasks and the request; the
// picture's marks and every number come from the topic's scene tables; motion cancels cleanly.
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { topicById } from '../../../lib/demo'
import { LessonThread } from '../state.svelte'
import { noPicture } from './scene'
import { Wheel } from './wheel.svelte'

let frames: Map<number, (t: number) => void>
let seq = 0

function flush(t: number) {
  const first = frames.entries().next().value
  if (!first) throw new Error('no animation frame scheduled')
  const [id, cb] = first
  frames.delete(id)
  cb(t)
}

const sine = () => {
  const th = new LessonThread('wheel-test', topicById('sine')!)
  th.picture = noPicture()
  return { th, wheel: new Wheel(th) }
}

beforeEach(() => {
  frames = new Map()
  seq = 0
  vi.stubGlobal('requestAnimationFrame', (cb: (t: number) => void) => {
    const id = ++seq
    frames.set(id, cb)
    return id
  })
  vi.stubGlobal('cancelAnimationFrame', (id: number) => {
    frames.delete(id)
  })
})

afterEach(() => {
  vi.restoreAllMocks()
  vi.unstubAllGlobals()
  vi.useRealTimers()
  frames.clear()
})

describe('Wheel', () => {
  it('keeps the angle in thread.value and reads the point from the scene tables', () => {
    const { th, wheel } = sine()
    expect(wheel.live?.at).toBe(th.value)
    wheel.move(30)
    expect(th.value).toBe(30)
    expect(wheel.live?.at).toBe(30)
    th.value = 150
    expect(wheel.live?.at).toBe(150)
    expect(wheel.facts(30).y).toBeCloseTo(0.5, 12)
    expect(wheel.facts(30).x).toBeCloseTo(0.8660254037844387, 12)
    expect(wheel.board?.point?.[0]).toBeCloseTo(wheel.facts(150).x, 12)
    expect(wheel.board?.point?.[1]).toBeCloseTo(wheel.facts(150).y, 12)
  })

  it('takes marks from the picture without duplicates', () => {
    const { th, wheel } = sine()
    th.picture = { lens: 'compare', start: 30, target: 150, marks: [30, 90, 90] }
    const marks = wheel.marks
    expect(marks.map((m) => m.angle)).toEqual([30, 90, 150])
    expect(marks.map((m) => m.role)).toEqual(['start', 'mark', 'target'])
    expect(marks.find((m) => m.angle === 90)).toMatchObject(wheel.facts(90))
    expect(new Set(marks.map((m) => m.angle)).size).toBe(marks.length)
  })

  it('clamps moves to 0..360 and rounds to whole degrees', () => {
    const { th, wheel } = sine()
    wheel.move(-20)
    expect(th.value).toBe(0)
    wheel.move(400)
    expect(th.value).toBe(360)
    wheel.move(44.6)
    expect(th.value).toBe(45)
    wheel.move(120.2, false)
    expect(th.value).toBe(120)
    expect(Number.isInteger(th.value)).toBe(true)
  })

  it('leaves a whole angle when stopped during a run', () => {
    vi.spyOn(performance, 'now').mockReturnValue(1000)
    const { th, wheel } = sine()
    wheel.turn()
    expect(wheel.playing).toBe(true)
    expect(frames.size).toBe(1)
    flush(1200)
    expect(th.value).toBeGreaterThan(0)
    expect(th.value).toBeLessThan(360)
    expect(Number.isInteger(th.value)).toBe(true)
    wheel.stop()
    expect(wheel.playing).toBe(false)
    expect(Number.isInteger(th.value)).toBe(true)
    expect(frames.size).toBe(0)
  })

  it('cancels frames and timers on destroy', () => {
    vi.spyOn(performance, 'now').mockReturnValue(1000)
    const { th, wheel } = sine()
    wheel.turn()
    expect(frames.size).toBe(1)
    wheel.destroy()
    expect(frames.size).toBe(0)
    expect(wheel.playing).toBe(false)

    vi.useFakeTimers()
    th.picture = { lens: 'compare', start: 30, target: 150, marks: [] }
    const replaying = new Wheel(th)
    replaying.replay()
    expect(vi.getTimerCount()).toBe(1)
    replaying.destroy()
    expect(vi.getTimerCount()).toBe(0)
    vi.advanceTimersByTime(1000)
    expect(frames.size).toBe(0)
  })
})
