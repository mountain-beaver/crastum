// The practice flow: routes, consent, Cancel, the core's answer path and what the summary claims.
import { afterEach, describe, expect, it, vi } from 'vitest'
import { PortError, type ContentPort } from '../../lib/bridge/port'
import type { Practice, PracticeReply, PracticeStep, RubricGrade } from '../../lib/bridge/practice'
import type { Preview, TutorPort } from '../../lib/bridge/tutor'
import type { Answer, Receipt, SessionOpened, SessionView } from '../../lib/bridge/wire'
import { data } from '../../lib/data/app.svelte'
import { MAX_ANSWER, PracticeFlow, type CoreStep, type ExplainStep } from './practice.svelte'

type Reply = PracticeReply<Practice | RubricGrade>
interface Call {
  name: 'tasks' | 'grade' | 'approve'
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
const consent: Reply = { route: 'needs_consent', preview: { request_id: 'host-1', digest: 'd1' } as unknown as Preview, network: { kind: 'on_device' } }

/** A core that grades `4` as right, one session per task. */
function fakeCore(guessable = false) {
  const views = new Map<string, SessionView>()
  const submitted: { client_event: string; answer: Answer }[] = []
  let failNext: PortError | null = null
  const open = (id: string): SessionOpened => ({ thread_id: 't', view: structuredClone(views.get(id)!), task: { scene: null } as never })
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
      const correct = 'value' in answer && answer.value === 4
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
      views.get(session_id)!.help.push(help)
      return help
    },
    solutionOffer: async ({ session_id }) => {
      views.get(session_id)!.solution_offered = true
      return open(session_id)
    },
    solutionConfirm: async () => {
      throw new PortError({ code: 'unavailable', message: 'no solutions here', retryable: false })
    },
  }
  vi.spyOn(data, 'attempt').mockImplementation((f) => f(port as ContentPort))
  vi.spyOn(data, 'call').mockImplementation(async (f) => f(port as ContentPort).catch(() => null))
  return { begin, submitted, failOnce: (e: PortError) => (failNext = e) }
}

function setup(host: 'native' | 'web' = 'native', guessable = false) {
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
    practiceApprove: (r: object) => open('approve', r),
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
  const flow = new PracticeFlow({ port: () => port, threadId: 't' })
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

  it('sends the tasks only once approved', async () => {
    const { flow, last } = setup()
    const done = flow.start('m1')
    last().finish(consent)
    await done
    expect([flow.phase, flow.preview?.digest]).toEqual(['consent', 'd1'])
    const approved = flow.approve()
    expect([flow.phase, flow.preview]).toEqual(['preparing', null])
    expect(last()).toMatchObject({ name: 'approve', args: { request_id: 'host-1', digest: 'd1' } })
    last().finish(tasks(explain))
    await approved
    expect(flow.phase).toBe('open')
  })

  it('drops a prepared request on decline', async () => {
    const { flow, last, calls, cancelled } = setup()
    const done = flow.start('m1')
    last().finish(consent)
    await done
    const id = calls[0].args.request_id
    flow.decline()
    expect([flow.phase, flow.after, flow.preview]).toEqual(['idle', null, null])
    expect(cancelled).toEqual([id])
    await flow.approve()
    expect(calls).toHaveLength(1)
  })

  it('applies a Cancel that came before the host knew the request', async () => {
    const { flow, last, calls, cancelled } = setup()
    const done = flow.start('m1')
    flow.cancel()
    expect(flow.phase).toBe('idle')
    last().finish(consent)
    await done
    const id = calls[0].args.request_id
    expect([flow.phase, flow.preview]).toEqual(['idle', null])
    expect(cancelled).toEqual([id, id])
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

  it('keeps the finished practice when New questions are declined', async () => {
    const { flow, last, begin } = setup()
    await begin(explain)
    await flow.skip()
    const done = flow.again()
    last().finish(consent)
    await done
    flow.decline()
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
    expect(flow.summary).toEqual({ total: 1, independent: 1, helped: 0, retried: 0, skipped: 0, explained: 0, addedToReview: 1 })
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
    expect(flow.summary).toEqual({ total: 0, independent: 0, helped: 0, retried: 0, skipped: 0, explained: 1, addedToReview: 0 })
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

  it('goes on after approval', async () => {
    const { flow, last } = await typed()
    const done = flow.submit()
    last().finish(consent)
    await done
    expect([flow.phase, (flow.step as ExplainStep).grading]).toEqual(['consent', true])
    const approved = flow.approve()
    expect(flow.phase).toBe('open')
    last().finish(graded)
    await approved
    expect(flow.step).toMatchObject({ status: 'done', grade })
  })

  it('returns to the typed answer on decline', async () => {
    const { flow, last, calls, cancelled } = await typed()
    const done = flow.submit()
    last().finish(consent)
    await done
    flow.decline()
    expect([flow.phase, flow.preview]).toEqual(['open', null])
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
  it('leaves out a correction after a wrong pick: the core makes no card for it', async () => {
    for (const [guessable, added] of [[true, 0], [false, 1]] as const) {
      const { flow, begin, answer } = setup('native', guessable)
      await begin(core('q1'))
      await answer('5')
      await answer('4')
      await flow.next()
      expect(flow.phase).toBe('summary')
      expect(flow.summary).toMatchObject({ total: 1, retried: 1, addedToReview: added })
      vi.restoreAllMocks()
    }
  })
})
