// The review store on the real core: the due queue, an answer with evidence, the count on
// screen, the replay of a retry; plus the evidence draft helpers and the due-time text.
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { WebPort } from '../../lib/bridge/webstore'
import { freshData, packTasks, rightDraft, sceneSetting, solveTopic, wrongDraft, type MemoryStorage } from '../../lib/data/core.fixture'
import { emptyEvidence, evidenceOf, submissionKey } from '../../lib/data/evidence'
import { dueText, localDayStart } from '../../lib/format'
import { resultLine } from './outcome'
import { outcomeOf, repairOf, review, rightText } from './review.svelte'

const HOUR = 3_600_000
const BASE = new Date(2026, 11, 16, 9, 0, 0).getTime()

let port: WebPort
let storage: MemoryStorage
beforeEach(async () => {
  vi.useFakeTimers({ toFake: ['Date'] })
  vi.setSystemTime(BASE)
  ;({ port, storage } = await freshData())
  review.reset()
})
afterEach(() => vi.useRealTimers())

/** Puts the right (or a wrong) answer for the head of the queue into the store's controls. */
function fill(right: boolean) {
  const item = review.current!
  const topic = item.pack.replace(/^atlas\./, '')
  const base = packTasks(topic).find((t) => t.id === item.task)!
  // The queue shows the version after the one used last: answer that one.
  const task = item.variant ? { ...base, ...(base as { variants?: object[] }).variants![item.variant - 1] } : base
  if (task.answer.kind === 'scene') {
    const s = sceneSetting(topic, task.answer.goal as number[])
    review.scene!.value = right ? s.value : s.value + 40
    review.scene!.shift = s.shift
  } else {
    review.draft = right ? rightDraft(task) : wrongDraft(task)
  }
}

describe('review store', () => {
  it('shows nothing due right after a first-try answer, and the next due time', async () => {
    await solveTopic(port, 'slope', 1)
    await review.load()
    expect(review.queue!.items).toHaveLength(0)
    expect(review.queue!.next_due_utc).toBeGreaterThan(BASE + 20 * HOUR)
    expect(review.current).toBeNull()
  })

  it('answers the due item with evidence, counts it at once and keeps it', async () => {
    await solveTopic(port, 'slope', 1)
    vi.setSystemTime(BASE + 73 * HOUR)
    await review.load()
    const item = review.current!
    expect(item.kind).toBe('delayed_transfer')
    expect(review.queue!.answered_today).toBe(0)
    fill(true)
    review.evidence = { confidence: 4, reasoning: 'Rise over run.', open: true }
    await review.answer()
    expect(review.answered!.receipt.correct).toBe(true)
    expect(review.queue!.answered_today).toBe(1)
    expect(review.current).toBeNull()
    // The evidence went with the answer, in the export v2 shapes.
    const stored = JSON.parse(storage.getItem('atlas.store')!)
    const ev = Object.values(stored.evidence as Record<string, { confidence?: number; reasoning?: string }>)
    expect(ev).toContainEqual(expect.objectContaining({ confidence: 4, reasoning: 'Rise over run.' }))
    expect(Object.keys(stored.review_answers)).toHaveLength(1)
    // The next read of the queue gives the same count; the item is gone.
    await review.next()
    expect(review.queue!.answered_today).toBe(1)
    expect(review.queue!.items.some((i) => i.task === item.task && i.kind === item.kind)).toBe(false)
  })

  it('shows the misconception repair after a wrong answer and keeps the draft fresh per item', async () => {
    await solveTopic(port, 'slope', 1)
    vi.setSystemTime(BASE + 73 * HOUR)
    await review.load()
    fill(false)
    review.evidence = { confidence: 5, reasoning: '', open: false }
    await review.answer()
    expect(review.answered!.receipt.correct).toBe(false)
    // The right answer arrives with the verdict (a scene goal has none), and is not stored.
    const given = review.answered!
    if (given.item.task_view.input.kind === 'scene') expect(given.receipt.expected).toBeUndefined()
    else {
      expect(given.receipt.expected).toBeDefined()
      expect(review.announcement).toContain(`Answer: ${rightText(given.receipt, given.item.task_view.input)}.`)
    }
    expect(storage.getItem('atlas.store')).not.toContain('"expected"')
    // The verdict carries the core's feedback; the panel shows its repair line.
    expect(review.answered!.receipt.feedback).toBeTruthy()
    expect(review.answered!.receipt.grade).toBe('not_yet')
    await review.next()
    expect(review.evidence).toEqual(emptyEvidence())
  })
})

describe('review store: screen states (review 04ui U1, U4, U8, U9, S4)', () => {
  it('U1: the position counts queued items, not the unused daily allowance', async () => {
    await solveTopic(port, 'slope', 1)
    vi.setSystemTime(BASE + 73 * HOUR)
    await review.load()
    const q = review.queue!
    // One item is due, nineteen of the twenty daily slots are still free.
    expect(q.items).toHaveLength(1)
    expect(q.remaining_today).toBe(19)
  })

  it('U8: the verdict stays until the next queue is in (the answered item never shows again)', async () => {
    await solveTopic(port, 'slope', 1)
    vi.setSystemTime(BASE + 73 * HOUR)
    await review.load()
    fill(true)
    await review.answer()
    const real = port.reviewQueue.bind(port)
    let release!: () => void
    const held = new Promise<void>((r) => (release = r))
    vi.spyOn(port, 'reviewQueue').mockImplementation(async (r) => {
      await held
      return real(r)
    })
    const next = review.next()
    // While the queue is read: still the verdict, never the old item.
    expect(review.answered).not.toBeNull()
    expect(review.current).toBeNull()
    release()
    await next
    expect(review.answered).toBeNull()
    expect(review.current).toBeNull()
    expect(review.announcement).toBe('Review finished for now.')
  })

  it('U8: a queue that cannot be read leaves the retry, not the answered item', async () => {
    await solveTopic(port, 'slope', 1)
    vi.setSystemTime(BASE + 73 * HOUR)
    await review.load()
    fill(true)
    await review.answer()
    vi.spyOn(port, 'reviewQueue').mockRejectedValue(new Error('down'))
    await review.next()
    expect(review.loadError).not.toBeNull()
    expect(review.answered).toBeNull()
    expect(review.current).toBeNull()
  })

  it('U4: the announcement carries the repair of a wrong answer', async () => {
    await solveTopic(port, 'slope', 1)
    vi.setSystemTime(BASE + 73 * HOUR)
    await review.load()
    fill(false)
    await review.answer()
    const r = review.answered!.receipt
    expect(repairOf(r)).toBeTruthy()
    expect(review.announcement).toContain('Not yet. Back for review')
    expect(review.announcement).toContain(repairOf(r))
  })

  it('keeps the answers of the day with their outcome, and starts again the next day', async () => {
    await solveTopic(port, 'slope', 1)
    vi.setSystemTime(BASE + 73 * HOUR)
    await review.load()
    fill(false)
    await review.answer()
    expect(review.history.map((h) => outcomeOf(h.receipt))).toEqual(['again'])
    expect(review.history).toHaveLength(review.queue!.answered_today)
    await review.next()
    expect(review.history).toHaveLength(1)
    vi.setSystemTime(BASE + 97 * HOUR)
    await review.load()
    expect(review.history).toEqual([])
    review.reset()
    expect(review.history).toEqual([])
  })

  it('reads the queue anew when the window is looked at on the next day', async () => {
    await solveTopic(port, 'slope', 1)
    vi.setSystemTime(BASE + 73 * HOUR)
    await review.load()
    fill(false)
    await review.answer()
    await review.next()
    const read = review.queue
    review.wake()
    await Promise.resolve()
    expect(review.queue).toBe(read)
    vi.setSystemTime(BASE + 97 * HOUR)
    review.wake()
    await vi.waitFor(() => expect(review.queue!.answered_today).toBe(0))
    expect(review.history).toEqual([])
  })

  it('counts from one when the answer is given after midnight', async () => {
    await solveTopic(port, 'slope', 1)
    vi.setSystemTime(BASE + 73 * HOUR)
    await review.load()
    review.queue = { ...review.queue!, answered_today: 4 }
    vi.setSystemTime(BASE + 97 * HOUR)
    fill(true)
    await review.answer()
    expect(review.queue!.answered_today).toBe(1)
    expect(review.history).toHaveLength(1)
  })

  it('names the outcome of every grade Review gives', () => {
    const of = (correct: boolean, grade: string) => outcomeOf({ correct, grade } as never)
    expect(of(true, 'first_try')).toBe('first')
    expect(of(true, 'weak_first_try')).toBe('picked')
    expect(of(true, 'delayed_transfer')).toBe('transfer')
    expect(of(false, 'not_yet')).toBe('again')
  })

  it('S4: a restore forgets the verdict, the announcement, the evidence and what was in flight', async () => {
    await solveTopic(port, 'slope', 1)
    vi.setSystemTime(BASE + 73 * HOUR)
    await review.load()
    fill(false)
    review.evidence = { confidence: 4, reasoning: 'x', open: true }
    await review.answer()
    expect(review.answered).not.toBeNull()
    review.error = 'old'
    review.reset()
    expect(review.answered).toBeNull()
    expect(review.queue).toBeNull()
    expect(review.announcement).toBe('')
    expect(review.error).toBeNull()
    expect(review.evidence).toEqual(emptyEvidence())
    // A read that started before the reset does not bring the old queue back.
    const real = port.reviewQueue.bind(port)
    let release!: () => void
    const held = new Promise<void>((r) => (release = r))
    vi.spyOn(port, 'reviewQueue').mockImplementation(async (r) => {
      await held
      return real(r)
    })
    const load = review.load()
    review.reset()
    release()
    await load
    expect(review.queue).toBeNull()
    expect(review.loading).toBe(false)
  })
})

describe('review store: overlapping reads (review 04ui M2)', () => {
  it('M2: a read in flight when the verdict is left never brings the answered item back', async () => {
    await solveTopic(port, 'slope', 1)
    vi.setSystemTime(BASE + 73 * HOUR)
    await review.load()
    const item = review.current!
    // A second read starts before the answer, takes the queue as it was and returns late.
    const real = port.reviewQueue.bind(port)
    let release!: () => void
    const held = new Promise<void>((r) => (release = r))
    const spy = vi.spyOn(port, 'reviewQueue').mockImplementationOnce(async (r) => {
      const stale = await real(r)
      await held
      return stale
    })
    const slow = review.load()
    expect(review.loading).toBe(true)
    fill(true)
    await review.answer()
    expect(review.answered).not.toBeNull()
    const next = review.next()
    release()
    await Promise.all([slow, next])
    expect(spy).toHaveBeenCalledTimes(2)
    expect(review.answered).toBeNull()
    // The answered item is not on screen again, so it cannot be answered twice.
    expect(review.current).toBeNull()
    expect(review.queue!.items.some((i) => i.task === item.task && i.kind === item.kind)).toBe(false)
    expect(review.queue!.answered_today).toBe(1)
  })

  it('M2: two loads at once share one read', async () => {
    const spy = vi.spyOn(port, 'reviewQueue')
    await Promise.all([review.load(), review.load()])
    expect(spy).toHaveBeenCalledTimes(1)
  })
})

describe('review store: late answers and replays (review 04ui L1, L2)', () => {
  it('L1: a verdict that returns after a restore is not shown', async () => {
    await solveTopic(port, 'slope', 1)
    vi.setSystemTime(BASE + 73 * HOUR)
    await review.load()
    fill(true)
    const real = port.reviewAnswer.bind(port)
    let release!: () => void
    const held = new Promise<void>((r) => (release = r))
    vi.spyOn(port, 'reviewAnswer').mockImplementation(async (r) => {
      const out = await real(r)
      await held
      return out
    })
    const answering = review.answer()
    expect(review.busy).toBe(true)
    review.reset()
    release()
    await answering
    expect(review.answered).toBeNull()
    expect(review.queue).toBeNull()
    expect(review.announcement).toBe('')
    expect(review.busy).toBe(false)
  })

  it('L2: a replayed answer counts for today on the queue on screen', async () => {
    await solveTopic(port, 'slope', 1)
    vi.setSystemTime(BASE + 73 * HOUR)
    await review.load()
    fill(true)
    const real = port.reviewAnswer.bind(port)
    vi.spyOn(port, 'reviewAnswer').mockImplementation(async (r) => ({ ...(await real(r)), replayed: true }))
    await review.answer()
    expect(review.answered).not.toBeNull()
    expect(review.queue!.answered_today).toBe(1)
  })
})

describe('review store: what the learner is told and what a retry sends', () => {
  it('echoes the version of the card, the same one on a retry', async () => {
    await solveTopic(port, 'slope', 1)
    vi.setSystemTime(BASE + 73 * HOUR)
    await review.load()
    fill(true)
    const item = review.current!
    item.variant = 2
    const sent: number[] = []
    vi.spyOn(port, 'reviewAnswer').mockImplementation(async (r) => {
      sent.push(r.variant)
      throw new Error('offline')
    })
    await review.answer()
    await review.answer()
    expect(sent).toEqual([2, 2])
    expect(review.current).not.toBeNull()
  })

  it('dates a miss with the word tomorrow', () => {
    const now = new Date(BASE)
    expect(resultLine('again', BASE + 24 * HOUR, now)).toMatch(/^Again · tomorrow at /)
  })
})

describe('evidence draft', () => {
  it('sends nothing when the learner left both controls alone', () => {
    expect(evidenceOf(emptyEvidence())).toBeUndefined()
    expect(evidenceOf({ confidence: null, reasoning: '  \n ', open: true })).toBeUndefined()
    expect(evidenceOf(null)).toBeUndefined()
  })

  it('keeps the confidence alone, normalizes line breaks and cuts at the limit', () => {
    expect(evidenceOf({ confidence: 2, reasoning: '', open: false })).toEqual({ confidence: 2 })
    expect(evidenceOf({ confidence: null, reasoning: 'a\r\nb\rc', open: true })).toEqual({ reasoning: 'a\nb\nc' })
    const long = '😀'.repeat(2100)
    expect([...evidenceOf({ confidence: null, reasoning: long, open: true })!.reasoning!]).toHaveLength(2000)
  })

  it('makes the evidence part of the submission identity', () => {
    const a = { value: '2' }
    expect(submissionKey(a, undefined)).toBe(submissionKey(a, undefined))
    expect(submissionKey(a, { confidence: 3 })).not.toBe(submissionKey(a, undefined))
    expect(submissionKey(a, { confidence: 3 })).not.toBe(submissionKey(a, { confidence: 4 }))
  })
})

describe('due time text', () => {
  const now = new Date(2026, 11, 16, 12, 0, 0)
  const at = (ms: number) => new Date(now.getTime() + ms)
  it('says now, minutes, hours, tomorrow or a date', () => {
    expect(dueText(at(-5000), now)).toBe('now')
    expect(dueText(at(25 * 60_000), now)).toBe('in 25 min')
    expect(dueText(at(5 * HOUR), now)).toBe('in 5 h')
    expect(dueText(new Date(2026, 11, 17, 9, 30), now)).toMatch(/^tomorrow at 0?9:30/)
    expect(dueText(new Date(2026, 11, 20, 9, 0), now)).toMatch(/^in 4 days, Sun 20 Dec$/)
  })

  it('starts the review day at local midnight', () => {
    expect(localDayStart(now)).toBe(new Date(2026, 11, 16).getTime())
  })
})

describe('review store: unknown, confidence and withdrawal', () => {
  it('submits unknown with no evidence even when confidence was picked, and keeps one record on double click', async () => {
    await solveTopic(port, 'slope', 1)
    vi.setSystemTime(BASE + 73 * HOUR)
    await review.load()
    review.evidence = { confidence: 5, reasoning: 'Not sure', open: true }
    const spy = vi.spyOn(port, 'reviewAnswer')
    await Promise.all([review.unknown(), review.unknown()])
    expect(spy).toHaveBeenCalledTimes(1)
    expect(spy.mock.calls[0][0].answer).toEqual({ kind: 'unknown' })
    expect(spy.mock.calls[0][0].evidence).toBeUndefined()
    expect(review.answered!.receipt.correct).toBe(false)
    expect(review.answered!.receipt.feedback.kind).toBe('not_known')
    expect(repairOf(review.answered!.receipt)).toBe('')
    expect(review.answered!.confidence).toBeUndefined()
    const stored = JSON.parse(storage.getItem('atlas.store')!)
    expect(Object.keys(stored.review_answers)).toHaveLength(1)
  })

  it('keeps confidence on Answered when sent and leaves it absent when none', async () => {
    await solveTopic(port, 'slope', 2)
    vi.setSystemTime(BASE + 73 * HOUR)
    await review.load()
    fill(false)
    review.evidence = { confidence: 4, reasoning: '', open: false }
    await review.answer()
    expect(review.answered!.confidence).toBe(4)
    await review.next()
    fill(true)
    await review.answer()
    expect(review.answered!.confidence).toBeUndefined()
  })

  it('moves to the next item on withdrawal without counting an unanswered task, and finishes on the last item', async () => {
    await solveTopic(port, 'slope', 2)
    vi.setSystemTime(BASE + 73 * HOUR)
    await review.load()
    expect(review.queue!.items).toHaveLength(2)
    const first = review.current!
    await port.places.taskWithdraw({ pack_id: first.pack, task_id: first.task, reason: 'unclear' })
    await review.withdraw()
    expect(review.history).toHaveLength(0)
    expect(review.queue!.answered_today).toBe(0)
    expect(review.current).not.toBeNull()
    expect(review.current!.task).not.toBe(first.task)

    const last = review.current!
    await port.places.taskWithdraw({ pack_id: last.pack, task_id: last.task, reason: 'off_topic' })
    await review.withdraw()
    expect(review.history).toHaveLength(0)
    expect(review.current).toBeNull()
    expect(review.answered).toBeNull()
    expect(review.announcement).toBe('Review finished for now.')
  })
})
