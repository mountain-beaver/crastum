// Aside persistence (`check`, `answer`, `points`), topic-switch races, lesson answer drafts,
// and rendered controls of MicroCheckStep and MicroCheckCard (stage 4 package 2).
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { render } from 'svelte/server'
import type { AsideKey, PlacesPort } from '../../lib/bridge/places'
import type { ContentPort } from '../../lib/bridge/port'
import type { Practice, PracticeStep } from '../../lib/bridge/practice'
import type { SessionOpened, SessionView } from '../../lib/bridge/wire'
import { emptyDraft } from '../../lib/data/answer'
import { data, threadIdOf } from '../../lib/data/app.svelte'
import { freshData } from '../../lib/data/core.fixture'
import { places } from '../../lib/data/places.svelte'
import { SubmitGate } from '../../lib/data/submit'
import { topicById } from '../../lib/demo/topics'
import { t } from '../../lib/i18n'
import { toast } from '../../lib/ui'
import {
  ASIDE_DELAY_MS,
  eraseAnswerAside,
  eraseCheckAside,
  parseKeptAnswer,
  resetAsideState,
  restoreAnswerAside,
  restoreCheckAside,
  saveAnswerAside,
  saveCheckAside,
} from './aside'
import MicroCheckCard from './MicroCheckCard.svelte'
import MicroCheckStep from './MicroCheckStep.svelte'
import { parseCheckSnapshot } from './practice-kept'
import { PracticeFlow, type CoreStep, type ExplainStep } from './practice.svelte'
import { beginTask, flush, loadLesson, submit } from './session'
import { LessonThread, lessonThread, resetLessonThreads } from './state.svelte'

function memoryPlaces() {
  const store = new Map<string, unknown>()
  const puts: { thread_id: string; key: AsideKey; value: unknown }[] = []
  let failPut = false
  const k = (thread_id: string, key: AsideKey) => `${thread_id}:${key}`
  const port = {
    threadAsideGet: vi.fn(async (r: { thread_id: string; key: AsideKey }) => (store.has(k(r.thread_id, r.key)) ? structuredClone(store.get(k(r.thread_id, r.key))) : null)),
    threadAsidePut: vi.fn(async (r: { thread_id: string; key: AsideKey; value: unknown }) => {
      puts.push({ ...r, value: structuredClone(r.value) })
      if (failPut) throw new Error('storage full')
      if (r.value == null) store.delete(k(r.thread_id, r.key))
      else store.set(k(r.thread_id, r.key), structuredClone(r.value))
    }),
  } as unknown as PlacesPort
  return { port, store, puts, setFailPut: (v: boolean) => (failPut = v) }
}

function fakeSession(overrides: Partial<SessionView> = {}): SessionOpened {
  const view = {
    session_id: 's-1',
    pack: { id: 'gen.p', rev: 1, digest: 'd' },
    task: 'q1',
    title: 'Task',
    prompt: 'What is 2 + 2?',
    mode: 'guided',
    policy: { hints: true, tutor: true },
    scene: null,
    input: { kind: 'integer' },
    draft_seq: 0,
    hints_used: 0,
    next_hint: 'attention',
    solution_offered: false,
    help: [],
    attempts: 0,
    solved: null,
    can_submit: true,
    phase: 'open',
    outcome: null,
    stuck: 0,
    guiding_turns: 0,
    ...overrides,
  } as SessionView
  return { thread_id: 't-1', view, task: { id: view.task, requires: [], title: view.title, prompt: view.prompt, scene: null, input: view.input, sources: [] } }
}

function makeCoreStep(session: SessionOpened, status: CoreStep['status'] = 'open'): CoreStep {
  return {
    kind: 'core',
    status,
    task_id: session.view.task,
    session,
    loading: false,
    draft: emptyDraft(session.view.input),
    error: null,
    unchanged: false,
    near: null,
    busy: false,
    hintBusy: false,
    correct: status === 'done' && session.view.solved ? true : null,
    solved: session.view.solved === true,
    independent: session.view.outcome === 'independently_solved',
    helped: session.view.outcome === 'solved_with_help',
    missed: session.view.outcome === 'solution_viewed',
    scheduled: session.view.solved === true || session.view.outcome === 'solution_viewed',
    tried: [],
    gate: new SubmitGate(),
    hintEvent: null,
    solutionEvent: null,
    revealTried: false,
  }
}

function makeExplainStep(status: ExplainStep['status'] = 'open'): ExplainStep {
  return {
    kind: 'explain',
    status,
    prompt: 'Why does sine wave?',
    key_points: ['height'],
    sample_answer: 'Height of the point.',
    text: '',
    grading: false,
    grade: status === 'done' ? { verdict: 'solid', matched_points: ['height'], missing_points: [], feedback: 'Good.' } : null,
    error: null,
    code: null,
  }
}

afterEach(() => {
  resetAsideState()
  resetLessonThreads()
  places.port = null
  vi.useRealTimers()
  vi.restoreAllMocks()
})

describe('check aside debounce, flush, close and silent failure', () => {
  it('writes after 400 ms, flushes immediately on page flush, and erases on close', async () => {
    vi.useFakeTimers()
    const mem = memoryPlaces()
    const flow = new PracticeFlow({ port: () => null, threadId: 't-1', places: () => mem.port })
    const practice: Practice = { title: 'T', pack: null, steps: [{ kind: 'explain', prompt: 'Why?', key_points: ['a'], sample_answer: 'b' }] }
    flow.practice = practice
    flow.steps = [makeExplainStep()]
    flow.after = 'm-1'
    flow.phase = 'open'
    ;(flow.steps[0] as ExplainStep).text = 'first'

    saveCheckAside('t-1', flow.snapshot()!, mem.port)
    expect(mem.puts).toHaveLength(0)

    await vi.advanceTimersByTimeAsync(ASIDE_DELAY_MS - 1)
    expect(mem.puts).toHaveLength(0)

    await vi.advanceTimersByTimeAsync(1)
    expect(mem.puts).toHaveLength(1)
    expect(mem.puts[0]).toMatchObject({ thread_id: 't-1', key: 'check', value: { v: 1, phase: 'open', after: 'm-1' } })

    // Pending write is flushed immediately by session.flush(th).
    ;(flow.steps[0] as ExplainStep).text = 'second'
    saveCheckAside('t-1', flow.snapshot()!, mem.port)
    expect(mem.puts).toHaveLength(1)
    const th = new LessonThread('t-1', null)
    flush(th)
    await Promise.resolve()
    expect(mem.puts).toHaveLength(2)
    expect((mem.puts[1].value as { steps: [{ text: string }] }).steps[0].text).toBe('second')

    await vi.advanceTimersByTimeAsync(0)
    // Changed and changed back within the pause: the state between them is not written.
    ;(flow.steps[0] as ExplainStep).text = 'third'
    saveCheckAside('t-1', flow.snapshot()!, mem.port)
    ;(flow.steps[0] as ExplainStep).text = 'second'
    saveCheckAside('t-1', flow.snapshot()!, mem.port)
    await vi.advanceTimersByTimeAsync(ASIDE_DELAY_MS * 2)
    expect(mem.puts).toHaveLength(2)

    // Closing cancels any pending write and erases with null.
    ;(flow.steps[0] as ExplainStep).text = 'third'
    saveCheckAside('t-1', flow.snapshot()!, mem.port)
    flow.close()
    await vi.advanceTimersByTimeAsync(ASIDE_DELAY_MS)
    expect(mem.puts).toHaveLength(3)
    expect(mem.puts[2]).toEqual({ thread_id: 't-1', key: 'check', value: null })
  })

  it('fails silently on threadAsidePut errors without toast or console.error', async () => {
    vi.useFakeTimers()
    const mem = memoryPlaces()
    mem.setFailPut(true)
    const toastSpy = vi.spyOn(toast, 'show')
    const errorSpy = vi.spyOn(console, 'error').mockImplementation(() => {})
    const flow = new PracticeFlow({ port: () => null, threadId: 't-err', places: () => mem.port })
    flow.practice = { title: 'T', pack: null, steps: [{ kind: 'explain', prompt: 'Why?', key_points: ['a'], sample_answer: 'b' }] }
    flow.steps = [makeExplainStep()]
    flow.phase = 'open'

    saveCheckAside('t-err', flow.snapshot()!, mem.port)
    await vi.advanceTimersByTimeAsync(ASIDE_DELAY_MS)
    eraseCheckAside('t-err', mem.port)
    await Promise.resolve()

    expect(toastSpy).not.toHaveBeenCalled()
    expect(errorSpy).not.toHaveBeenCalled()
  })
})

describe('switching topics and late reads during restoreCheckAside', () => {
  it('never applies topic A draft when switching quickly to topic B', async () => {
    const step: PracticeStep = { kind: 'explain', prompt: 'From A', key_points: ['k'], sample_answer: 's' }
    const snapA = parseCheckSnapshot({
      v: 1,
      phase: 'open',
      after: 'm-a',
      practice: { title: 'A', pack: null, steps: [step] },
      index: 0,
      saved: false,
      steps: [{ kind: 'explain', status: 'open', text: 'typed in A', grade: null }],
    })!

    let resolveA!: (v: unknown) => void
    let resolveB!: (v: unknown) => void
    const port = {
      threadAsideGet: vi.fn((r: { thread_id: string }) =>
        new Promise((resolve) => {
          if (r.thread_id === 't-a') resolveA = resolve
          else resolveB = resolve
        }),
      ),
      threadAsidePut: vi.fn(async () => {}),
    } as unknown as PlacesPort

    const thA = new LessonThread('t-a', null)
    const thB = new LessonThread('t-b', null)
    let active: LessonThread = thA
    const makeFlow = (threadId: string) => new PracticeFlow({ port: () => null, threadId, places: () => port })

    const pA = restoreCheckAside(thA, () => active === thA, makeFlow, port)
    // Switch quickly to B before A finishes reading.
    active = thB
    const pB = restoreCheckAside(thB, () => active === thB, makeFlow, port)

    resolveB(null)
    resolveA(snapA)
    expect(await pB).toBe(false)
    expect(await pA).toBe(false)
    expect(thB.practice).toBeNull()
    expect(thA.practice).toBeNull()

    // Returning to A later still restores A cleanly.
    active = thA
    const pA2 = restoreCheckAside(thA, () => active === thA, makeFlow, port)
    resolveA(snapA)
    expect(await pA2).toBe(true)
    expect(thA.practice?.phase).toBe('open')
    expect((thA.practice?.step as ExplainStep).text).toBe('typed in A')
    expect(thB.practice).toBeNull()
  })

  it('never lets a late read replace a check that has already begun', async () => {
    const step: PracticeStep = { kind: 'explain', prompt: 'Old', key_points: ['k'], sample_answer: 's' }
    const oldSnap = parseCheckSnapshot({
      v: 1,
      phase: 'open',
      after: 'm-old',
      practice: { title: 'Old', pack: null, steps: [step] },
      index: 0,
      saved: false,
      steps: [{ kind: 'explain', status: 'open', text: 'stale', grade: null }],
    })!

    let resolveRead!: (v: unknown) => void
    const port = {
      threadAsideGet: vi.fn(() => new Promise((r) => (resolveRead = r))),
      threadAsidePut: vi.fn(async () => {}),
    } as unknown as PlacesPort

    const th = new LessonThread('t-race', null)
    const makeFlow = (threadId: string) => new PracticeFlow({ port: () => null, threadId, places: () => port })
    const reading = restoreCheckAside(th, () => true, makeFlow, port)

    // Meanwhile the learner begins a brand new check.
    const started = new PracticeFlow({ port: () => null, threadId: 't-race', places: () => port })
    started.phase = 'preparing'
    started.after = 'm-new'
    th.practice = started

    resolveRead(oldSnap)
    expect(await reading).toBe(false)
    expect(th.practice).toBe(started)
    expect(th.practice.after).toBe('m-new')
    expect(port.threadAsidePut).not.toHaveBeenCalled()
  })
})

describe('lesson own task answer draft (key answer)', () => {
  beforeEach(async () => {
    await freshData()
  })

  it('saves, restores for the exact unsolved task without confidence/reasoning, and erases on submit', async () => {
    vi.useFakeTimers()
    const mem = memoryPlaces()
    places.port = mem.port
    const topic = topicById('ohm')!
    const th = lessonThread(threadIdOf('ohm'), topic)
    await loadLesson(th, topic)
    // Open a non-scene task of ohm.
    const nonScene = data.pack('ohm')!.tasks.find((task) => task.input.kind !== 'scene')!
    await beginTask(th, topic, nonScene.id)
    expect(th.session?.view.input.kind).not.toBe('scene')

    // Type an answer and set confidence/reasoning (which must never be persisted or restored).
    if (th.session!.view.input.kind === 'choice') th.answer.key = th.session!.view.input.options[0].key
    else if (th.session!.view.input.kind === 'boolean') th.answer.bool = true
    else th.answer.text = '123'
    th.evidence = { confidence: 5, reasoning: 'secret reasoning', open: true }

    saveAnswerAside(th, mem.port)
    await vi.advanceTimersByTimeAsync(ASIDE_DELAY_MS)
    const stored = mem.store.get(`${th.id}:answer`) as Record<string, unknown>
    expect(stored).toMatchObject({
      v: 1,
      pack_id: th.session!.view.pack.id,
      pack_rev: th.session!.view.pack.rev,
      task_id: nonScene.id,
      session_id: th.session!.view.session_id,
    })
    expect(JSON.stringify(stored)).not.toContain('confidence')
    expect(JSON.stringify(stored)).not.toContain('reasoning')

    // Simulate restart with a fresh LessonThread: answer restores, evidence stays empty.
    const restarted = new LessonThread(th.id, topic)
    restarted.session = th.session
    const ok = await restoreAnswerAside(restarted, th.session!, () => true, mem.port)
    expect(ok).toBe(true)
    expect(restarted.answer).toEqual(th.answer)
    expect(restarted.evidence).toEqual({ confidence: null, reasoning: '', open: false })

    // Submitting erases the stored draft immediately.
    await submit(th, topic)
    expect(mem.store.has(`${th.id}:answer`)).toBe(false)
  })

  it('erases when task identity differs or task is solved, and ignores scene tasks', async () => {
    const mem = memoryPlaces()
    const s1 = fakeSession({ session_id: 's-1', pack: { id: 'p', rev: 1, digest: 'd' }, task: 'q1', input: { kind: 'integer' } })
    const sDifferentTask = fakeSession({ session_id: 's-2', pack: { id: 'p', rev: 1, digest: 'd' }, task: 'q2', input: { kind: 'integer' } })
    const sDifferentRev = fakeSession({ session_id: 's-1', pack: { id: 'p', rev: 2, digest: 'd' }, task: 'q1', input: { kind: 'integer' } })
    const sSolved = fakeSession({ session_id: 's-1', pack: { id: 'p', rev: 1, digest: 'd' }, task: 'q1', input: { kind: 'integer' }, solved: true, phase: 'done' })
    const sScene = fakeSession({ session_id: 's-scene', pack: { id: 'p', rev: 1, digest: 'd' }, task: 'q-scene', input: { kind: 'scene', scene: 'unit_circle' } })

    const draftVal = { v: 1, pack_id: 'p', pack_rev: 1, task_id: 'q1', session_id: 's-1', draft: { text: '42', key: null, keys: [], order: [], bool: null } }

    for (const other of [sDifferentTask, sDifferentRev, sSolved]) {
      mem.store.set('t-1:answer', structuredClone(draftVal))
      const th = new LessonThread('t-1', null)
      th.session = other
      expect(await restoreAnswerAside(th, other, () => true, mem.port)).toBe(false)
      expect(th.answer.text).toBe('')
      expect(mem.store.has('t-1:answer')).toBe(false)
    }

    // Scene task leaves answer aside completely untouched.
    mem.store.set('t-scene:answer', structuredClone(draftVal))
    const thScene = new LessonThread('t-scene', null)
    thScene.session = sScene
    thScene.answer.text = 'ignored'
    saveAnswerAside(thScene, mem.port)
    expect(await restoreAnswerAside(thScene, sScene, () => true, mem.port)).toBe(false)
    expect(mem.store.has('t-scene:answer')).toBe(true)

    // Damaged values never throw and are rejected by parseKeptAnswer.
    for (const bad of [null, undefined, [], 'x', { ...draftVal, v: 2 }, { ...draftVal, pack_rev: -1 }, { ...draftVal, draft: 'bad' }]) {
      expect(parseKeptAnswer(bad)).toBeNull()
    }

    // Explicit erase works and cancels pending writes.
    mem.store.set('t-1:answer', structuredClone(draftVal))
    const th1 = new LessonThread('t-1', null)
    th1.session = s1
    eraseAnswerAside('t-1', mem.port)
    await Promise.resolve()
    expect(mem.store.has('t-1:answer')).toBe(false)
  })
})

describe('MicroCheckStep and MicroCheckCard rendering rules', () => {
  function flowWith(steps: (CoreStep | ExplainStep)[], opts: { phase?: PracticeFlow['phase']; takeaways?: Practice['takeaways']; pointsSaved?: boolean } = {}) {
    const flow = new PracticeFlow({ port: () => null, threadId: 't-ui' })
    flow.practice = {
      title: 'Check',
      pack: steps.some((s) => s.kind === 'core') ? { pack_id: 'gen.p', rev: 1 } : null,
      steps: steps.map((s) =>
        s.kind === 'core'
          ? { kind: 'core', task_id: s.task_id }
          : { kind: 'explain', prompt: s.prompt, key_points: s.key_points, sample_answer: s.sample_answer },
      ),
      ...(opts.takeaways ? { takeaways: opts.takeaways } : {}),
    }
    flow.steps = steps
    flow.index = 0
    flow.phase = opts.phase ?? 'open'
    flow.pointsSaved = opts.pointsSaved ?? false
    return flow
  }

  it('shows I don’t know and TaskMenu for open core tasks with help, and hides them when forbidden or explain', () => {
    const openCore = render(MicroCheckStep, { props: { flow: flowWith([makeCoreStep(fakeSession())]) } }).body
    expect(openCore).toContain('data-testid="check-unknown"')
    expect(openCore).toContain(t('common.answer.unknown'))
    expect(openCore).toContain('data-testid="task-menu"')
    expect(openCore).toContain('data-testid="check-skip"')

    for (const forbidden of [
      fakeSession({ policy: { hints: false, tutor: true } }),
      fakeSession({ mode: 'solo', policy: { hints: false, tutor: false } }),
      fakeSession({ mode: 'exam', policy: { hints: false, tutor: false } }),
    ]) {
      const html = render(MicroCheckStep, { props: { flow: flowWith([makeCoreStep(forbidden)]) } }).body
      expect(html).not.toContain('data-testid="check-unknown"')
      expect(html).toContain('data-testid="task-menu"')
    }

    const explainHtml = render(MicroCheckStep, { props: { flow: flowWith([makeExplainStep()]) } }).body
    expect(explainHtml).not.toContain('data-testid="check-unknown"')
    expect(explainHtml).not.toContain('data-testid="task-menu"')
  })

  it('holds choice options for open recall prompts, shows them for option-bound prompts and finished tasks', () => {
    const choiceSpec = {
      kind: 'choice' as const,
      options: [
        { key: 'a', text: '3' },
        { key: 'b', text: '4' },
      ],
    }

    const recall = render(MicroCheckStep, {
      props: { flow: flowWith([makeCoreStep(fakeSession({ prompt: 'What is 2 + 2?', input: choiceSpec }))]) },
    }).body
    expect(recall).toContain('data-testid="options-open"')
    expect(recall).not.toContain('data-testid="choice"')

    const bound = render(MicroCheckStep, {
      props: { flow: flowWith([makeCoreStep(fakeSession({ prompt: 'Which of these equals 4?', input: choiceSpec }))]) },
    }).body
    expect(bound).not.toContain('data-testid="options-open"')
    expect(bound).toContain('data-testid="choice"')

    const done = render(MicroCheckStep, {
      props: { flow: flowWith([makeCoreStep(fakeSession({ prompt: 'What is 2 + 2?', input: choiceSpec, solved: true, phase: 'done' }), 'done')]) },
    }).body
    expect(done).not.toContain('data-testid="options-open"')
    expect(done).toContain('data-testid="choice"')
  })

  it('renders summary without score or error when all tasks are withdrawn', () => {
    const withdrawn = makeCoreStep(fakeSession(), 'withdrawn')
    const flow = flowWith([withdrawn], { phase: 'summary' })
    const html = render(MicroCheckCard, { props: { flow, onconnect: () => {}, onreview: () => {}, oncontinue: () => {} } }).body
    expect(html).toContain(t('lesson.check.done'))
    expect(html).not.toContain('solved independently')
    expect(html).not.toContain('role="alert"')
  })

  it('shows check-next-starts only after points write succeeded and at least one point is open or compared', () => {
    const openStep = makeCoreStep(fakeSession(), 'skipped')
    const solvedStep = makeCoreStep(fakeSession({ solved: true, phase: 'done', outcome: 'independently_solved', attempts: 1 }), 'done')
    const takeaways = [{ text: 'Idea', tasks: [0] }]

    // Before pointsSaved -> hidden.
    const before = render(MicroCheckCard, {
      props: { flow: flowWith([openStep], { phase: 'summary', takeaways, pointsSaved: false }), onconnect: () => {}, onreview: () => {}, oncontinue: () => {} },
    }).body
    expect(before).not.toContain('data-testid="check-next-starts"')

    // After pointsSaved with an open point -> shown.
    const withOpen = render(MicroCheckCard, {
      props: { flow: flowWith([openStep], { phase: 'summary', takeaways, pointsSaved: true }), onconnect: () => {}, onreview: () => {}, oncontinue: () => {} },
    }).body
    expect(withOpen).toContain('data-testid="check-next-starts"')
    expect(withOpen).toContain(t('lesson.check.nextStarts'))

    // After pointsSaved with a compared (explain) point -> shown.
    const withCompared = render(MicroCheckCard, {
      props: { flow: flowWith([makeExplainStep('done')], { phase: 'summary', takeaways, pointsSaved: true }), onconnect: () => {}, onreview: () => {}, oncontinue: () => {} },
    }).body
    expect(withCompared).toContain('data-testid="check-next-starts"')

    // After pointsSaved when every point is solved -> hidden.
    const allSolved = render(MicroCheckCard, {
      props: { flow: flowWith([solvedStep], { phase: 'summary', takeaways, pointsSaved: true }), onconnect: () => {}, onreview: () => {}, oncontinue: () => {} },
    }).body
    expect(allSolved).not.toContain('data-testid="check-next-starts"')
  })
})

describe('sessionOpen mock sanity', () => {
  it('never leaks unhandled rejections when sessionOpen throws', async () => {
    const port: Partial<ContentPort> = {
      sessionOpen: async () => {
        throw new Error('gone')
      },
    }
    vi.spyOn(data, 'call').mockImplementation(async (f) => f(port as ContentPort).catch(() => null))
    const mem = memoryPlaces()
    const flow = new PracticeFlow({ port: () => null, threadId: 't-gone', places: () => mem.port })
    const snap = {
      v: 1,
      phase: 'open',
      after: 'm-1',
      practice: { title: 'T', pack: { pack_id: 'gen.p', rev: 1 }, steps: [{ kind: 'core', task_id: 'q1' }] },
      index: 0,
      saved: false,
      steps: [
        {
          kind: 'core',
          status: 'open',
          task_id: 'q1',
          session_id: 's-missing',
          draft: { text: '1', key: null, keys: [], order: [], bool: null },
          correct: null,
          solved: false,
          independent: false,
          helped: false,
          missed: false,
          scheduled: false,
          revealTried: false,
          tried: [],
        },
      ],
    }
    expect(await flow.restore(snap)).toBe(false)
    expect(flow.phase).toBe('idle')
    expect(mem.puts).toEqual([{ thread_id: 't-gone', key: 'check', value: null }])
  })
})
