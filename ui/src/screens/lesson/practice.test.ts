// The practice flow: routes, Cancel, the core's answer path and what the summary claims.
import { afterEach, describe, expect, it, vi } from 'vitest'
import type { PlacesPort } from '../../lib/bridge/places'
import { PortError, type ContentPort } from '../../lib/bridge/port'
import type { Practice, PracticeReply, PracticeStep, RubricGrade, Takeaway } from '../../lib/bridge/practice'
import type { TutorPort } from '../../lib/bridge/tutor'
import type { Answer, Receipt, SessionOpened, SessionView } from '../../lib/bridge/wire'
import { data } from '../../lib/data/app.svelte'
import { toast } from '../../lib/ui'
import { MAX_ANSWER, PracticeFlow, returnOf, type CoreStep, type ExplainStep } from './practice.svelte'

type Reply = PracticeReply<Practice | RubricGrade>
interface Call {
  name: 'tasks' | 'grade'
  args: Record<string, unknown>
  finish: (r: Reply) => void
  fail: (e: unknown) => void
}

const explain: PracticeStep = { kind: 'explain', prompt: 'Why?', key_points: ['height', 'sign'], sample_answer: 'Because.' }
const core = (id: string): PracticeStep => ({ kind: 'core', task_id: id })
const practice = (...steps: PracticeStep[]): Practice => ({ title: 'T', steps, pack: steps.some((s) => s.kind === 'core') ? { pack_id: 'gen.p', rev: 1 } : null })
const tasks = (...steps: PracticeStep[]): Reply => ({ route: 'finished', code: 'valid', value: practice(...steps) })
const grade: RubricGrade = { verdict: 'solid', matched_points: ['height'], missing_points: [], feedback: 'Fine.' }
const graded: Reply = { route: 'finished', code: 'valid', value: grade }

/** A core that grades `4` as right, one session per task. */
function fakeCore(guessable = false) {
  const views = new Map<string, SessionView>()
  const submitted: { client_event: string; answer: Answer }[] = []
  const offers: string[] = []
  const confirms: { session_id: string; client_event: string }[] = []
  let failNext: PortError | null = null
  let failConfirm: PortError | null = null
  /** The core's rule: the solution is offered only after the hint. */
  let laddered = false
  const open = (id: string): SessionOpened => {
    const view = views.get(id)
    if (!view) throw new PortError({ code: 'not_found', message: 'missing session', retryable: false })
    return { thread_id: 't', view: structuredClone(view), task: { scene: null } as never }
  }
  const begin = (id: string) => {
    if (!views.has(id))
      views.set(id, { session_id: id, prompt: '2 + 2 = ?', input: { kind: 'integer' }, mode: 'guided', policy: { hints: true, tutor: true }, help: [], next_hint: 'attention', solution_offered: false, attempts: 0, solved: null, phase: 'open', outcome: null } as unknown as SessionView)
    return open(id)
  }
  const port: Partial<ContentPort> = {
    sessionOpen: async (r) => open(r.session_id),
    attemptSubmit: async ({ session_id, client_event, answer }) => {
      if (failNext) {
        const e = failNext
        failNext = null
        throw e
      }
      submitted.push({ client_event, answer })
      const v = views.get(session_id)!
      v.attempts += 1
      const correct = 'text' in answer && answer.text === '4' // a number field sends what was typed
      const hints = v.help.length
      if (correct) {
        v.solved = true
        v.phase = 'done'
        v.outcome = hints ? 'solved_with_help' : guessable && v.attempts > 1 ? 'solved_by_elimination' : 'independently_solved'
      }
      const receipt: Receipt = { session_id, client_event, attempt_id: `a${submitted.length}`, correct, feedback: null, hints_at_submission: hints, solved: correct, misconception: null }
      return { receipt, replayed: false, next: null }
    },
    hintRequest: async ({ session_id }) => {
      const help = { level: 'attention', content: { kind: 'text', text: 'Count.' }, replayed: false } as const
      const v = views.get(session_id)!
      v.help.push(help)
      if (laddered) v.next_hint = 'worked_example'
      return help
    },
    solutionOffer: async ({ session_id }) => {
      offers.push(session_id)
      const v = views.get(session_id)!
      if (laddered && v.next_hint !== 'worked_example') throw new PortError({ code: 'unavailable', message: 'hints first', retryable: false })
      v.solution_offered = true
      return open(session_id)
    },
    solutionConfirm: async ({ session_id, client_event }) => {
      confirms.push({ session_id, client_event })
      if (failConfirm) {
        const e = failConfirm
        failConfirm = null
        throw e
      }
      if (!laddered) throw new PortError({ code: 'unavailable', message: 'no solutions here', retryable: false })
      const v = views.get(session_id)!
      v.phase = 'done'
      v.outcome = 'solution_viewed'
      const help = { level: 'worked_example', content: { kind: 'answer', answer: { kind: 'integer', value: 4 } }, replayed: false } as const
      v.help.push(help)
      return help
    },
  }
  vi.spyOn(data, 'attempt').mockImplementation((f) => f(port as ContentPort))
  vi.spyOn(data, 'call').mockImplementation(async (f) => f(port as ContentPort).catch(() => null))
  return {
    views,
    begin,
    submitted,
    offers,
    confirms,
    failOnce: (e: PortError) => (failNext = e),
    failConfirmOnce: (e: PortError) => (failConfirm = e),
    ladder: () => (laddered = true),
  }
}

function setup(host: 'native' | 'web' = 'native', guessable = false, placesPort: PlacesPort | null = null) {
  const content = fakeCore(guessable)
  const calls: Call[] = []
  const cancelled: string[] = []
  const begun: Record<string, unknown>[] = []
  const open = (name: Call['name'], args: object) =>
    new Promise<Reply>((finish, fail) => calls.push({ name, args: args as Record<string, unknown>, finish, fail }))
  let beginError: PortError | null = null
  const port = {
    host,
    practiceFromThread: (r: object) => open('tasks', r),
    practiceGrade: (r: object) => open('grade', r),
    practiceBegin: async (r: { session_id: string }) => {
      if (beginError) {
        const e = beginError
        beginError = null
        throw e
      }
      begun.push(r as unknown as Record<string, unknown>)
      return content.begin(r.session_id)
    },
    chatCancel: async (r: { request_id: string }) => void cancelled.push(r.request_id),
  } as unknown as TutorPort
  const flow = new PracticeFlow({ port: () => port, threadId: 't', places: () => placesPort })
  const last = () => calls[calls.length - 1]
  /** Starts and answers with these steps. */
  async function begin(...steps: PracticeStep[]) {
    const done = flow.start('m1')
    last().finish(tasks(...steps))
    await done
  }
  async function answer(value: string) {
    const step = flow.step as CoreStep
    step.draft.text = value
    await flow.submit()
  }
  return { flow, calls, cancelled, begun, content, last, begin, answer, failBegin: (e: PortError) => (beginError = e) }
}

afterEach(() => vi.restoreAllMocks())

describe('asking for tasks', () => {
  it('opens the first step, and the core session of it', async () => {
    const { flow, last, begun } = setup()
    const done = flow.start('m1', 9)
    expect(flow.phase).toBe('preparing')
    expect(last().args).toMatchObject({ thread_id: 't', count: 3 })
    last().finish(tasks(core('q1'), explain))
    await done
    expect(flow.phase).toBe('open')
    expect(flow.after).toBe('m1')
    expect(flow.steps).toHaveLength(2)
    expect((flow.step as CoreStep).session?.view.prompt).toBe('2 + 2 = ?')
    expect(begun[0]).toMatchObject({ pack_id: 'gen.p', pack_rev: 1, task_id: 'q1', thread_id: 't' })
    expect(begun[0].session_id).toMatch(/^s-g[0-9a-f]{16}\.guided\.q1$/)
  })

  it.each([
    [{ route: 'unavailable', code: 'practice_no_conversation' } as Reply, 'practice_no_conversation'],
    [{ route: 'finished', code: 'practice_invalid', value: null } as Reply, 'practice_invalid'],
    [{ route: 'finished', code: 'valid', value: practice() } as Reply, 'practice_invalid'],
  ])('says why there are no tasks', async (reply, code) => {
    const { flow, last } = setup()
    const done = flow.start('m1')
    last().finish(reply)
    await done
    expect([flow.phase, flow.code]).toEqual(['failed', code])
  })

  it('goes back to idle on a cancelled reply, and keeps the reason of a thrown error', async () => {
    const { flow, last } = setup()
    let done = flow.start('m1')
    last().finish({ route: 'finished', code: 'cancelled', value: null })
    await done
    expect(flow.phase).toBe('idle')
    done = flow.start('m1')
    last().fail(new PortError({ code: 'tutor', message: 'x', retryable: false, detail: { reason: 'cli_failed' } }))
    await done
    expect([flow.phase, flow.code]).toEqual(['failed', 'cli_failed'])
    done = flow.again()
    expect(flow.phase).toBe('preparing')
    last().finish(tasks(explain))
    await done
    expect([flow.phase, flow.after]).toEqual(['open', 'm1'])
  })

  it('needs a model in the web demo and without a port', async () => {
    const web = setup('web')
    await web.flow.start('m1')
    expect([web.flow.phase, web.flow.code]).toEqual(['failed', 'needs_model'])
    expect(web.calls).toHaveLength(0)
    const none = new PracticeFlow({ port: () => null, threadId: 't' })
    await none.start('m1')
    expect(none.code).toBe('needs_model')
    none.close()
    expect([none.phase, none.code, none.after]).toEqual(['idle', null, null])
  })

  it('tells the host to stop on Cancel and drops what still comes', async () => {
    const { flow, last, calls, cancelled } = setup()
    const done = flow.start('m1')
    flow.cancel()
    expect(flow.phase).toBe('idle')
    last().finish(tasks(explain))
    await done
    expect([flow.phase, flow.after, flow.practice]).toEqual(['idle', null, null])
    expect(cancelled).toEqual([calls[0].args.request_id])
  })

  it('drops the reply of an older request', async () => {
    const { flow, calls } = setup()
    const first = flow.start('m1')
    flow.cancel()
    const second = flow.start('m2')
    calls[0].finish(tasks(core('old')))
    await first
    expect([flow.phase, flow.practice]).toEqual(['preparing', null])
    calls[1].finish(tasks(explain))
    await second
    expect([flow.phase, flow.after, flow.steps[0].kind]).toEqual(['open', 'm2', 'explain'])
  })

  it('keeps the finished practice when New questions are cancelled', async () => {
    const { flow, begin } = setup()
    await begin(explain)
    await flow.skip()
    void flow.again()
    flow.cancel()
    expect([flow.phase, flow.after, flow.steps.length]).toEqual(['summary', 'm1', 1])
  })
})

describe('core tasks', () => {
  it('counts a first right answer as solved independently and added to Review', async () => {
    const { flow, begin, answer } = setup()
    await begin(core('q1'))
    await answer('4')
    expect(flow.step).toMatchObject({ status: 'done', correct: true, independent: true })
    await flow.next()
    expect(flow.phase).toBe('summary')
    expect(flow.summary).toEqual({ total: 1, independent: 1, helped: 0, retried: 0, skipped: 0, explained: 0, addedToReview: 1, tomorrow: 0, holds: 1, leftOut: 0 })
  })

  it('does not call a second try independent, and does not send one answer twice', async () => {
    const { flow, begin, answer, content } = setup()
    await begin(core('q1'))
    await answer('5')
    expect(flow.step).toMatchObject({ status: 'open', correct: false })
    await answer('5')
    expect((flow.step as CoreStep).unchanged).toBe(true)
    expect(content.submitted).toHaveLength(1)
    flow.edited()
    await answer('4')
    expect(flow.summary).toMatchObject({ independent: 0, helped: 0, retried: 1, addedToReview: 1 })
  })

  it('counts a hint as help', async () => {
    const { flow, begin, answer } = setup()
    await begin(core('q1'))
    await flow.requestHint()
    expect((flow.step as CoreStep).session?.view.help).toHaveLength(1)
    await answer('4')
    expect(flow.summary).toMatchObject({ independent: 0, helped: 1, addedToReview: 1 })
  })

  it('says why an empty answer and a refused solution did nothing', async () => {
    const { flow, begin, answer, content } = setup()
    await begin(core('q1'))
    await answer('')
    expect((flow.step as CoreStep).error).toBeTruthy()
    expect(content.submitted).toHaveLength(0)
    await flow.offerSolution()
    await flow.confirmSolution()
    expect((flow.step as CoreStep).error).toBeTruthy()
    expect(flow.step?.status).toBe('open')
  })

  it('repeats a failed delivery with the same event', async () => {
    const { flow, begin, answer, content } = setup()
    await begin(core('q1'))
    content.failOnce(new PortError({ code: 'busy', message: 'x', retryable: true }))
    await answer('4')
    expect((flow.step as CoreStep).error).toBeTruthy()
    await answer('4')
    expect(content.submitted).toHaveLength(1)
    expect(flow.summary.independent).toBe(1)
  })

  it('offers the session again when it could not be opened, and can skip it', async () => {
    const { flow, begin, failBegin } = setup()
    failBegin(new PortError({ code: 'tutor', message: 'x', retryable: false, detail: { reason: 'internal' } }))
    await begin(core('q1'), core('q2'))
    expect(flow.step).toMatchObject({ session: null, loading: false })
    expect((flow.step as CoreStep).error).toBeTruthy()
    await flow.load()
    expect((flow.step as CoreStep).session).not.toBeNull()
    await flow.skip()
    expect(flow.index).toBe(1)
    expect((flow.step as CoreStep).session).not.toBeNull()
    await flow.next()
    expect(flow.index).toBe(1)
    await flow.skip()
    expect(flow.summary).toMatchObject({ total: 2, independent: 0, skipped: 2, addedToReview: 0 })
  })
})

describe('explain answers', () => {
  async function typed(text = 'It is the height.') {
    const s = setup()
    await s.begin(explain)
    ;(s.flow.step as ExplainStep).text = text
    return s
  }

  it('never counts a verdict as solved or as added to Review', async () => {
    const { flow, last } = await typed()
    const done = flow.submit()
    expect(last().args).toMatchObject({ prompt: 'Why?', key_points: ['height', 'sign'], learner_answer: 'It is the height.' })
    last().finish(graded)
    await done
    expect(flow.step).toMatchObject({ status: 'done', grading: false, grade })
    await flow.next()
    expect(flow.summary).toEqual({ total: 0, independent: 0, helped: 0, retried: 0, skipped: 0, explained: 1, addedToReview: 0, tomorrow: 0, holds: 0, leftOut: 0 })
  })

  it('refuses an empty and a too long answer with a reason', async () => {
    for (const text of ['  ', 'я'.repeat(MAX_ANSWER + 1)]) {
      const { flow, calls } = await typed(text)
      await flow.submit()
      expect((flow.step as ExplainStep).error).toBeTruthy()
      expect(calls).toHaveLength(1)
      vi.restoreAllMocks()
    }
  })

  it('keeps the text when the comparison fails, and can try again', async () => {
    const { flow, last } = await typed()
    let done = flow.submit()
    last().finish({ route: 'finished', code: 'invalid_output', value: null })
    await done
    expect(flow.step).toMatchObject({ status: 'open', grading: false, code: 'invalid_output', text: 'It is the height.' })
    done = flow.submit()
    last().fail(new PortError({ code: 'tutor', message: 'x', retryable: true, detail: { reason: 'network_unreachable' } }))
    await done
    expect(flow.step).toMatchObject({ code: 'network_unreachable', text: 'It is the height.' })
    flow.edited()
    expect((flow.step as ExplainStep).code).toBeNull()
  })

  it('returns to the typed answer on Cancel', async () => {
    const { flow, calls, cancelled } = await typed()
    void flow.submit()
    flow.cancel()
    expect(flow.phase).toBe('open')
    expect(flow.step).toMatchObject({ grading: false, code: null, text: 'It is the height.' })
    expect(cancelled).toEqual([calls[1].args.request_id])
  })

  it('drops the verdict of a cancelled or skipped comparison', async () => {
    const { flow, last, calls, cancelled } = await typed()
    let done = flow.submit()
    flow.cancel()
    last().finish(graded)
    await done
    expect(flow.step).toMatchObject({ status: 'open', grading: false, grade: null })
    done = flow.submit()
    await flow.skip()
    last().finish(graded)
    await done
    expect(cancelled).toEqual([calls[1].args.request_id, calls[2].args.request_id])
    expect(flow.summary).toMatchObject({ skipped: 1, explained: 0 })
  })
})

describe('what enters Review', () => {
  it('brings back tomorrow a correction after a wrong answer, a wrong pick included (D-113)', async () => {
    for (const guessable of [true, false]) {
      const { flow, begin, answer } = setup('native', guessable)
      await begin(core('q1'))
      await answer('5')
      const step = flow.step as CoreStep
      // The task goes on: nothing is said about tomorrow yet.
      expect(returnOf(step)).toBeNull()
      await answer('4')
      expect(returnOf(step)).toBe('tomorrow')
      await flow.next()
      expect(flow.phase).toBe('summary')
      expect(flow.summary).toMatchObject({ total: 1, retried: 1, addedToReview: 1, tomorrow: 1, holds: 0, leftOut: 0 })
      vi.restoreAllMocks()
    }
  })

  it('shows the solution on a skip after a mistake, not on a skip without an answer', async () => {
    const { flow, begin, answer, content } = setup()
    content.ladder()
    await begin(core('q1'), core('q2'))
    await answer('5')
    const step = flow.step as CoreStep
    await flow.skip()
    // The learner stays to read it beside their own answer; Next goes on.
    expect(flow.index).toBe(0)
    expect(step).toMatchObject({ status: 'done', session: { view: { outcome: 'solution_viewed' } } })
    expect(returnOf(step)).toBe('tomorrow')
    // The second press of the same key does not pass the answer unread.
    await flow.next()
    expect(flow.index).toBe(0)
    vi.spyOn(Date, 'now').mockReturnValue(Date.now() + 700)
    await flow.next()
    await flow.skip()
    expect(flow.summary).toMatchObject({ skipped: 1, tomorrow: 1, leftOut: 1, addedToReview: 1 })
    vi.restoreAllMocks()
  })

  it('never traps a skip when the solution cannot be shown', async () => {
    const { flow, begin, answer } = setup()
    await begin(core('q1'))
    await answer('5')
    await flow.skip()
    expect(flow.step).toMatchObject({ status: 'open' })
    await flow.skip()
    expect(flow.summary).toMatchObject({ skipped: 1, tomorrow: 1 })
  })

  it('says a task solved at once holds, and counts a viewed solution as back tomorrow', async () => {
    const first = setup()
    await first.begin(core('q1'))
    await first.answer('4')
    expect(returnOf(first.flow.step as CoreStep)).toBe('holds')
    vi.restoreAllMocks()

    const shown = setup()
    await shown.begin(core('q1'))
    shown.content.ladder()
    await shown.flow.showSolution()
    await shown.flow.confirmSolution()
    expect(returnOf(shown.flow.step as CoreStep)).toBe('tomorrow')
    expect(shown.flow.summary).toMatchObject({ tomorrow: 1, holds: 0, addedToReview: 1 })
  })
})

describe('another task asked for while a check is open', () => {
  it('ends the open check, its step skipped, and asks for the new one', async () => {
    const { flow, begin, last, calls } = setup()
    await begin(core('q1'))
    const step = flow.step as CoreStep
    flow.replace('m2', 1, 'give me another task')
    expect(step.status).toBe('skipped')
    expect(flow.phase).toBe('preparing')
    expect(flow.after).toBe('m2')
    expect(calls).toHaveLength(2)
    expect(last().args).toMatchObject({ count: 1, ask: 'give me another task' })
    // Cancelled there: back to the check that ended, not to the open one.
    flow.cancel()
    expect([flow.phase, flow.summary.skipped, flow.summary.leftOut]).toEqual(['summary', 1, 1])
  })

  it('replaces a request that is still on its way', async () => {
    const { flow, last, calls, cancelled } = setup()
    void flow.start('m1', 1, 'a task')
    flow.replace('m2', 1, 'another one')
    expect(cancelled).toHaveLength(1)
    expect(calls).toHaveLength(2)
    expect(last().args).toMatchObject({ ask: 'another one' })
  })

  it('waits for an answer that is being graded', async () => {
    const { flow, begin, calls } = setup()
    await begin(core('q1'))
    const step = flow.step as CoreStep
    step.draft.text = '4'
    const graded = flow.submit()
    flow.replace('m2', 1, 'another one')
    expect(calls).toHaveLength(1)
    expect(step.status).toBe('open')
    await graded
    expect(step.status).toBe('done')
    expect(calls).toHaveLength(2)
    expect(flow.phase).toBe('preparing')
  })

  it('waits for a comparison, and for one that is cancelled', async () => {
    for (const end of ['graded', 'cancel'] as const) {
      const { flow, begin, last, calls } = setup()
      await begin(explain)
      const step = flow.step as ExplainStep
      step.text = 'Height.'
      const sent = flow.submit()
      flow.replace('m2', 1, 'another one')
      expect(calls).toHaveLength(2)
      if (end === 'graded') {
        last().finish(graded)
        await sent
        expect(step.status).toBe('done')
      } else {
        flow.cancel()
        expect(step.status).toBe('skipped')
      }
      expect(last().args).toMatchObject({ ask: 'another one' })
      expect(flow.phase).toBe('preparing')
      vi.restoreAllMocks()
    }
  })
})

describe('typed answers and the solution', () => {
  it('keeps a close answer off the record: a note, the text stays, gone on the next edit', async () => {
    const { flow, begin, answer, content } = setup()
    await begin(core('q1'))
    await answer('5')
    content.failOnce(new PortError({ code: 'session', message: 'not asked', retryable: false, detail: { kind: 'not_asked', why: 'other' } }))
    flow.edited()
    await answer('6')
    const step = flow.step as CoreStep
    expect(step).toMatchObject({ near: 'other', correct: null, error: null, status: 'open', busy: false })
    expect(step.draft.text).toBe('6')
    expect(content.submitted).toHaveLength(1)
    flow.edited()
    expect(step.near).toBeNull()
  })

  it('takes the hints the core wants first, then offers the solution', async () => {
    const { flow, begin, content } = setup()
    await begin(core('q1'))
    content.ladder()
    await flow.showSolution()
    const step = flow.step as CoreStep
    expect(step.session?.view.help).toHaveLength(1)
    expect(step.session?.view.solution_offered).toBe(true)
    expect(step).toMatchObject({ status: 'open', error: null })
    await flow.confirmSolution()
    expect(step.status).toBe('done')
    expect(flow.viewed).toBe(1)
  })

  it('asks for what the learner asked, and again after a failure', async () => {
    const { flow, last } = setup()
    let done = flow.start('m1', 1, 'give me a task')
    expect(last().args).toMatchObject({ count: 1, ask: 'give me a task' })
    last().finish({ route: 'finished', code: 'practice_invalid', value: null })
    await done
    done = flow.again()
    expect(last().args).toMatchObject({ count: 1, ask: 'give me a task' })
    last().finish(tasks(explain))
    await done
  })
})

describe('summary points and saving', () => {
  function withTakeaways(steps: PracticeStep[], takeaways?: Takeaway[]): Reply {
    return { route: 'finished', code: 'valid', value: { ...practice(...steps), takeaways } }
  }

  it('returns an empty list when takeaways are missing or empty', async () => {
    const { flow, last } = setup()
    expect(flow.points).toEqual([])
    let done = flow.start('m1')
    last().finish(withTakeaways([core('q1')]))
    await done
    expect(flow.points).toEqual([])
    done = flow.again()
    last().finish(withTakeaways([core('q1')], []))
    await done
    expect(flow.points).toEqual([])
  })

  it('derives fate for solved, helped, tomorrow, mixed, skipped, explain, out-of-range and empty tasks', async () => {
    const { flow, last, answer } = setup()
    const takeaways: Takeaway[] = [
      { text: 'Solved alone', tasks: [0] },
      { text: 'Solved with help', tasks: [1] },
      { text: 'Missed then solved', tasks: [2] },
      { text: 'Missed overrides solved', tasks: [0, 2] },
      { text: 'Skipped task', tasks: [3] },
      { text: 'Explain task only', tasks: [4] },
      { text: 'Skipped beside explained', tasks: [3, 4] },
      { text: 'Out of range', tasks: [-1, 99] },
      { text: 'No linked tasks', tasks: [] },
    ]
    const done = flow.start('m1')
    last().finish(withTakeaways([core('q1'), core('q2'), core('q3'), core('q4'), explain], takeaways))
    await done

    // q1: solved independently
    await answer('4')
    await flow.next()
    // q2: solved with help
    await flow.requestHint()
    await answer('4')
    await flow.next()
    // q3: missed then solved
    await answer('5')
    flow.edited()
    await answer('4')
    await flow.next()
    // q4: skipped without an answer
    await flow.skip()
    // explain: graded solid (never proof)
    ;(flow.step as ExplainStep).text = 'Height.'
    const grading = flow.submit()
    last().finish(graded)
    await grading
    await flow.next()

    expect(flow.phase).toBe('summary')
    expect(flow.points).toEqual([
      { text: 'Solved alone', fate: 'solved' },
      { text: 'Solved with help', fate: 'solved' },
      { text: 'Missed then solved', fate: 'tomorrow' },
      { text: 'Missed overrides solved', fate: 'tomorrow' },
      { text: 'Skipped task', fate: 'open' },
      { text: 'Explain task only', fate: 'compared' },
      { text: 'Skipped beside explained', fate: 'compared' },
      { text: 'Out of range', fate: 'open' },
      { text: 'No linked tasks', fate: 'open' },
    ])
  })

  it('leaves a point open when its explain task was skipped', async () => {
    const { flow, last } = setup()
    const done = flow.start('m1')
    last().finish(withTakeaways([explain], [{ text: 'Not explained', tasks: [0] }]))
    await done
    await flow.skip()
    expect(flow.points).toEqual([{ text: 'Not explained', fate: 'open' }])
  })

  it('marks a core task with a viewed solution as tomorrow', async () => {
    const { flow, last, content } = setup()
    content.ladder()
    const done = flow.start('m1')
    last().finish(withTakeaways([core('q1')], [{ text: 'Viewed solution', tasks: [0] }]))
    await done
    await flow.showSolution()
    await flow.confirmSolution()
    await flow.next()
    expect(flow.points).toEqual([{ text: 'Viewed solution', fate: 'tomorrow' }])
  })

  it('counts a reopened already-solved core step as solved without changing summary numbers', async () => {
    const { flow, last, content } = setup()
    const baseBegin = content.begin
    // Pre-solve the session before load() opens it.
    const spy = vi.spyOn(flow.options.port()!, 'practiceBegin').mockImplementation(async (r) => {
      const opened = baseBegin(r.session_id)
      opened.view.solved = true
      opened.view.phase = 'done'
      opened.view.attempts = 1
      opened.view.outcome = 'independently_solved'
      return opened
    })
    const done = flow.start('m1')
    last().finish(withTakeaways([core('q1')], [{ text: 'Already solved', tasks: [0] }]))
    await done
    spy.mockRestore()

    expect(flow.points).toEqual([{ text: 'Already solved', fate: 'solved' }])
    expect(flow.summary).toMatchObject({ total: 1, independent: 0, helped: 0, retried: 0 })
  })

  it('saves points once, blocks double press, retries after failure, and resets on a new practice', async () => {
    const { flow, last } = setup()
    const done = flow.start('m1')
    last().finish(withTakeaways([explain], [{ text: 'First [[1:idea]]', tasks: [] }, { text: 'Second idea', tasks: [] }]))
    await done

    // In-flight guard: second call while saving does nothing.
    let resolveSave!: (ok: boolean) => void
    const calls: string[] = []
    const pending = flow.savePoints((text) => {
      calls.push(text)
      return new Promise<boolean>((r) => (resolveSave = r))
    })
    expect(flow.saving).toBe(true)
    expect(await flow.savePoints(async () => true)).toBe(false)
    expect(calls).toHaveLength(1)
    expect(calls[0]).toBe('To remember tomorrow\n- First idea\n- Second idea')

    // Failure allows trying again.
    resolveSave(false)
    expect(await pending).toBe(false)
    expect([flow.saving, flow.saved]).toEqual([false, false])

    // Thrown error also allows trying again.
    expect(
      await flow.savePoints(async () => {
        throw new Error('disk full')
      }),
    ).toBe(false)
    expect([flow.saving, flow.saved]).toEqual([false, false])

    // Success sticks for this practice and blocks further saves.
    expect(await flow.savePoints(async () => true)).toBe(true)
    expect([flow.saving, flow.saved]).toEqual([false, true])
    expect(await flow.savePoints(async () => true)).toBe(false)

    // Opening a new practice resets saved state.
    const again = flow.again()
    last().finish(withTakeaways([explain], [{ text: 'Fresh point', tasks: [] }]))
    await again
    expect([flow.saving, flow.saved]).toEqual([false, false])
  })
})

describe("I don't know", () => {
  it('offers and confirms in one click, shows solution, marks missed and tomorrow', async () => {
    const { flow, begin, content } = setup()
    content.ladder()
    await begin(core('q1'))
    await flow.dontKnow()
    const step = flow.step as CoreStep
    expect(step.status).toBe('done')
    expect(step.missed).toBe(true)
    expect(step.scheduled).toBe(true)
    expect(step.session?.view.outcome).toBe('solution_viewed')
    expect(step.session?.view.help.some((h) => h.level === 'worked_example')).toBe(true)
    expect(returnOf(step)).toBe('tomorrow')
    expect(flow.viewed).toBe(1)
    expect(flow.summary).toMatchObject({ total: 1, independent: 0, helped: 0, skipped: 0, leftOut: 0, tomorrow: 1, addedToReview: 1 })
    expect(content.confirms).toHaveLength(1)
  })

  it('only confirms when the solution is already offered', async () => {
    const { flow, begin, content } = setup()
    content.ladder()
    await begin(core('q1'))
    await flow.showSolution()
    const offersBefore = content.offers.length
    expect((flow.step as CoreStep).session?.view.solution_offered).toBe(true)
    await flow.dontKnow()
    expect(content.offers.length).toBe(offersBefore)
    expect(content.confirms).toHaveLength(1)
    expect(flow.step?.status).toBe('done')
  })

  it('records only once on double click (concurrent and after done)', async () => {
    const { flow, begin, content } = setup()
    content.ladder()
    await begin(core('q1'))
    await Promise.all([flow.dontKnow(), flow.dontKnow()])
    await flow.dontKnow()
    expect(content.confirms).toHaveLength(1)
    expect(flow.step?.status).toBe('done')
  })

  it('keeps the task open and usable with the usual error if confirm fails after offer', async () => {
    const { flow, begin, content, answer } = setup()
    content.ladder()
    await begin(core('q1'))
    content.failConfirmOnce(new PortError({ code: 'busy', message: 'locked', retryable: true }))
    await flow.dontKnow()
    const step = flow.step as CoreStep
    expect(step.status).toBe('open')
    expect(step.error).toBeTruthy()
    expect(step.session?.view.solution_offered).toBe(true)
    expect(returnOf(step)).toBeNull()

    // Retrying only confirms (does not offer again) with the same client_event.
    const offersAfterFail = content.offers.length
    await flow.dontKnow()
    expect(content.offers.length).toBe(offersAfterFail)
    expect(content.confirms).toHaveLength(2)
    expect(content.confirms[1].client_event).toBe(content.confirms[0].client_event)
    expect(step.status).toBe('done')
    expect(step.error).toBeNull()

    // Also verify task stays answerable after a failed confirm before retry.
    const second = setup()
    second.content.ladder()
    await second.begin(core('q2'))
    second.content.failConfirmOnce(new PortError({ code: 'unavailable', message: 'nope', retryable: false }))
    await second.flow.dontKnow()
    expect(second.flow.step?.status).toBe('open')
    await second.answer('4')
    expect(second.flow.step?.status).toBe('done')
    void answer
  })

  it('does nothing when policy forbids help (exam, Solo) or on explain tasks; skip records nothing', async () => {
    const { flow, begin, content } = setup()
    content.ladder()
    await begin(core('q1'), explain)
    const step = flow.step as CoreStep
    // Solo / no hints / exam.
    step.session!.view.policy.hints = false
    await flow.dontKnow()
    expect(content.offers).toHaveLength(0)
    expect(content.confirms).toHaveLength(0)
    expect(step.status).toBe('open')

    step.session!.view.policy.hints = true
    step.session!.view.mode = 'solo'
    await flow.dontKnow()
    step.session!.view.mode = 'exam'
    await flow.dontKnow()
    expect(content.offers).toHaveLength(0)

    // Skip on an unanswered core task records nothing.
    step.session!.view.mode = 'guided'
    await flow.skip()
    expect(content.submitted).toHaveLength(0)
    expect(content.offers).toHaveLength(0)
    expect(content.confirms).toHaveLength(0)

    // Explain task: dontKnow is a no-op.
    await flow.dontKnow()
    expect(flow.step?.status).toBe('open')
  })
})

describe('withdrawing a core task', () => {
  it('excludes a withdrawn middle step from totals and points while keeping its recorded history', async () => {
    const { flow, last, answer } = setup()
    const done = flow.start('m1')
    last().finish({
      route: 'finished',
      code: 'valid',
      value: {
        ...practice(core('q1'), core('q2')),
        takeaways: [
          { text: 'First point', tasks: [0] },
          { text: 'Second point', tasks: [1] },
        ],
      },
    })
    await done

    // Miss q1 first so history is recorded and missed=true, then withdraw it.
    await answer('5')
    const first = flow.steps[0] as CoreStep
    expect(first.tried).toHaveLength(1)
    expect(first.missed).toBe(true)

    await flow.withdraw()
    expect(first.status).toBe('withdrawn')
    // Recorded history stays untouched.
    expect(first.tried).toHaveLength(1)
    expect(flow.index).toBe(1)
    expect(flow.phase).toBe('open')

    // Solve q2 and finish.
    await answer('4')
    await flow.next()
    expect(flow.phase).toBe('summary')
    expect(flow.summary).toEqual({ total: 1, independent: 1, helped: 0, retried: 0, skipped: 0, explained: 0, addedToReview: 1, tomorrow: 0, holds: 1, leftOut: 0 })
    // Withdrawn task's point is not "tomorrow".
    expect(flow.points).toEqual([
      { text: 'First point', fate: 'open' },
      { text: 'Second point', fate: 'solved' },
    ])
  })

  it('goes straight to summary when the last task is withdrawn, with no score when all were withdrawn', async () => {
    const { flow, begin, content } = setup()
    content.ladder()
    await begin(core('q1'), core('q2'))
    await flow.withdraw()
    expect(flow.index).toBe(1)
    expect(flow.phase).toBe('open')
    await flow.withdraw()
    expect(flow.phase).toBe('summary')
    expect(flow.code).toBeNull()
    expect(flow.viewed).toBe(0)
    expect(flow.summary).toEqual({ total: 0, independent: 0, helped: 0, retried: 0, skipped: 0, explained: 0, addedToReview: 0, tomorrow: 0, holds: 0, leftOut: 0 })
  })
})

describe('snapshot and restore', () => {
  it('round-trips a half-done check with an explain and a core step without grading or confidence', async () => {
    const { flow, begin, last, answer } = setup()
    await begin(core('q1'), explain)
    await answer('5')
    const coreStep = flow.step as CoreStep
    coreStep.draft.text = '4'
    // Advance to explain by skipping? Keep core open and move? Test core done + explain grading!
    await answer('4')
    await flow.next()
    const exp = flow.step as ExplainStep
    exp.text = 'Because of the unit circle height'
    // Start grading (do not finish it): snapshot must NOT record grading: true.
    void flow.submit()
    expect(exp.grading).toBe(true)

    const snap = flow.snapshot()
    expect(snap).not.toBeNull()
    expect(snap!.v).toBe(1)
    expect(snap!.after).toBe('m1')
    expect(snap!.index).toBe(1)
    expect(JSON.stringify(snap)).not.toContain('grading')
    expect(JSON.stringify(snap)).not.toContain('confidence')

    // Restore into a fresh PracticeFlow (simulating restart).
    const restored = new PracticeFlow({ port: () => flow.options.port(), threadId: 't' })
    expect(await restored.restore(snap)).toBe(true)
    expect(restored.phase).toBe('open')
    expect(restored.after).toBe('m1')
    expect(restored.index).toBe(1)
    expect((restored.steps[0] as CoreStep).solved).toBe(true)
    expect((restored.steps[0] as CoreStep).missed).toBe(true)
    expect(restored.steps[1]).toMatchObject({ kind: 'explain', status: 'open', text: 'Because of the unit circle height', grading: false, grade: null })

    // Summary also survives snapshot -> restore.
    last().finish(graded)
    await Promise.resolve()
    ;(restored.steps[1] as ExplainStep).grade = grade
    ;(restored.steps[1] as ExplainStep).status = 'done'
    await restored.next()
    expect(restored.phase).toBe('summary')
    const summarySnap = restored.snapshot()
    expect(summarySnap?.phase).toBe('summary')
    const afterSummaryRestart = new PracticeFlow({ port: () => flow.options.port(), threadId: 't' })
    expect(await afterSummaryRestart.restore(summarySnap)).toBe(true)
    expect(afterSummaryRestart.phase).toBe('summary')
  })

  it('lets the core view win over the snapshot when solved elsewhere', async () => {
    const { flow, begin, content } = setup()
    await begin(core('q1'))
    const step = flow.step as CoreStep
    step.draft.text = '3'
    const snap = flow.snapshot()!
    expect(snap.steps[0]).toMatchObject({ status: 'open', solved: false })

    // Solved elsewhere in the core before restore.
    const view = content.views.get(step.session!.view.session_id)!
    view.attempts = 1
    view.solved = true
    view.phase = 'done'
    view.outcome = 'independently_solved'

    const restored = new PracticeFlow({ port: () => flow.options.port(), threadId: 't' })
    expect(await restored.restore(snap)).toBe(true)
    expect(restored.steps[0]).toMatchObject({ status: 'done', solved: true, independent: true, correct: true, scheduled: true })
  })

  it('rejects damaged values without throwing, and erases when a core session cannot be opened', async () => {
    const puts: unknown[] = []
    const placesPort = {
      threadAsideGet: async () => null,
      threadAsidePut: async (r: unknown) => void puts.push(r),
    } as unknown as PlacesPort
    const { flow, begin, content } = setup('native', false, placesPort)
    await begin(core('q1'))
    const valid = flow.snapshot()!

    const damaged: unknown[] = [
      null,
      undefined,
      [],
      'corrupt',
      42,
      { ...valid, v: 2 },
      { ...valid, v: '1' },
      { ...valid, index: 999 },
      { ...valid, index: -1 },
      { ...valid, index: 0.5 },
      { ...valid, phase: 'preparing' },
      { ...valid, steps: [] },
      { ...valid, practice: { ...valid.practice, pack: null } },
      { ...valid, steps: [{ kind: 'explain', status: 'done', text: 'x', grade: null }] },
    ]
    for (const bad of damaged) {
      const f = new PracticeFlow({ port: () => flow.options.port(), threadId: 't', places: () => placesPort })
      expect(await f.restore(bad)).toBe(false)
      expect(f.phase).toBe('idle')
    }
    expect(puts).toHaveLength(0)

    // Remove the session from the core -> restore fails and erases the check draft.
    content.views.clear()
    const missing = new PracticeFlow({ port: () => flow.options.port(), threadId: 't', places: () => placesPort })
    expect(await missing.restore(valid)).toBe(false)
    expect(missing.phase).toBe('idle')
    expect(puts).toEqual([{ thread_id: 't', key: 'check', value: null }])
  })
})

describe('points aside on summary', () => {
  it('writes KeptPoint[] on summary, re-writes on change, skips when no takeaways, and stays silent on failure', async () => {
    const puts: { thread_id: string; key: string; value: unknown }[] = []
    let fail = false
    const placesPort = {
      threadAsideGet: async () => null,
      threadAsidePut: async (r: { thread_id: string; key: string; value: unknown }) => {
        puts.push(structuredClone(r))
        if (fail) throw new Error('disk full')
      },
    } as unknown as PlacesPort

    const { flow, last } = setup('native', false, placesPort)
    let done = flow.start('m1')
    last().finish({
      route: 'finished',
      code: 'valid',
      value: {
        ...practice(core('q1'), explain),
        takeaways: [
          { text: 'Point A', tasks: [0] },
          { text: 'Point B', tasks: [1] },
        ],
      },
    })
    await done

    await flow.skip()
    await flow.skip()
    await Promise.resolve()
    expect(flow.phase).toBe('summary')
    expect(puts).toEqual([
      {
        thread_id: 't',
        key: 'points',
        value: [
          { text: 'Point A', state: 'open' },
          { text: 'Point B', state: 'open' },
        ],
      },
    ])
    expect(flow.pointsSaved).toBe(true)

    // If a point changes, syncPoints writes again.
    ;(flow.steps[1] as ExplainStep).grade = grade
    expect(await flow.syncPoints()).toBe(true)
    expect(puts).toHaveLength(2)
    expect(puts[1].value).toEqual([
      { text: 'Point A', state: 'open' },
      { text: 'Point B', state: 'compared' },
    ])

    // No takeaways: nothing written over the older points.
    done = flow.again()
    last().finish(tasks(explain))
    await done
    await flow.skip()
    await Promise.resolve()
    expect(puts).toHaveLength(2)
    expect(flow.pointsSaved).toBe(false)

    // Write failure is silent (no toast, no console.error), pointsSaved stays false.
    fail = true
    const toastSpy = vi.spyOn(toast, 'show')
    const errSpy = vi.spyOn(console, 'error').mockImplementation(() => {})
    done = flow.again()
    last().finish({
      route: 'finished',
      code: 'valid',
      value: { ...practice(explain), takeaways: [{ text: 'Point C', tasks: [0] }] },
    })
    await done
    await flow.skip()
    await Promise.resolve()
    expect(flow.pointsSaved).toBe(false)
    expect(toastSpy).not.toHaveBeenCalled()
    expect(errSpy).not.toHaveBeenCalled()
  })
})
