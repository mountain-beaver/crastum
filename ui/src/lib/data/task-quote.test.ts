import { describe, expect, it } from 'vitest'
import { render } from 'svelte/server'
import type { Help, SessionOpened } from '../bridge/wire'
import { emptyDraft } from './answer'
import { SubmitGate } from './submit'
import MicroCheckStep from '../../screens/lesson/MicroCheckStep.svelte'
import { PracticeFlow } from '../../screens/lesson/practice.svelte'
import Question from '../../screens/lesson/Question.svelte'
import { LessonThread } from '../../screens/lesson/state.svelte'
import { topics } from '../demo'
import { buildTaskQuote, shownHelpQuote } from './task-quote'

describe('buildTaskQuote', () => {
  it('includes task, learner answer, verdict and explanation without leaking an unshown right answer', () => {
    const q = buildTaskQuote({
      prompt: 'What is [[1:sin 30°]]?',
      learnerAnswer: '0.8',
      verdict: 'Not correct.',
      explanation: 'Check the height at [[1:30°]].',
      rightAnswer: null,
      label: 'Ask about this',
    })
    expect(q.kind).toBe('excerpt')
    expect(q.label).toBe('Ask about this')
    expect(q.text).toContain('Task: What is sin 30°?')
    expect(q.text).toContain('My answer: 0.8')
    expect(q.text).toContain('Verdict: Not correct.')
    expect(q.text).toContain('Explanation:\nCheck the height at 30°.')
    expect(q.text).not.toContain('Right answer:')
  })

  it('includes the right answer only when provided (already visible on screen)', () => {
    const q = buildTaskQuote({
      prompt: 'What is sin 30°?',
      learnerAnswer: '0.8',
      verdict: 'Solution viewed.',
      rightAnswer: '0.5',
      label: 'Ask about this',
    })
    expect(q.text).toContain('Right answer: 0.5')
  })
})

describe('shownHelpQuote', () => {
  it('returns null rightAnswer when only hints were shown, and returns it when solution was shown', () => {
    const hintsOnly: Help[] = [{ level: 'attention', content: { kind: 'text', text: 'Look at the angle.' }, replayed: false }]
    expect(shownHelpQuote(hintsOnly)).toEqual({ explanation: 'Look at the angle.', rightAnswer: null })

    const withSolution: Help[] = [
      ...hintsOnly,
      { level: 'worked_example', content: { kind: 'answer', answer: { kind: 'integer', value: 4 }, steps: ['2 + 2 = 4'] }, replayed: false },
    ]
    expect(shownHelpQuote(withSolution, () => '4')).toEqual({
      explanation: 'Look at the angle.\n2 + 2 = 4',
      rightAnswer: '4',
    })
  })
})

describe('Ask about this button visibility', () => {
  function fakeSession(done: boolean): SessionOpened {
    return {
      task: { id: 'task-1', title: 'Height', scene: null },
      view: {
        session_id: 's-1',
        task: 'task-1',
        prompt: 'Find sin 30°',
        input: { kind: 'integer' },
        phase: done ? 'done' : 'open',
        solved: done,
        outcome: done ? 'independently_solved' : null,
        attempts: done ? 1 : 0,
        help: [],
        next_hint: null,
        solution_offered: false,
        policy: { hints: true, solution: true, mode: 'guided' },
      },
    } as unknown as SessionOpened
  }

  function openFlow(status: 'open' | 'done'): PracticeFlow {
    const flow = new PracticeFlow({ port: () => null, threadId: 't-test' })
    flow.phase = 'open'
    flow.steps = [
      {
        kind: 'core',
        status,
        task_id: 'task-1',
        session: fakeSession(status === 'done'),
        loading: false,
        draft: emptyDraft({ kind: 'integer' }),
        error: null,
        unchanged: false,
        near: null,
        busy: false,
        hintBusy: false,
        correct: status === 'done' ? true : null,
        solved: status === 'done',
        independent: status === 'done',
        helped: false,
        missed: false,
        scheduled: status === 'done',
        tried: [],
        gate: new SubmitGate(),
        hintEvent: null,
        solutionEvent: null,
        revealTried: false,
      },
    ]
    flow.index = 0
    return flow
  }

  it('hides check-ask before verdict and when onask is omitted (Solo or exam), shows it after verdict', () => {
    const before = render(MicroCheckStep, { props: { flow: openFlow('open'), onask: () => {} } }).body
    expect(before).not.toContain('data-testid="check-ask"')

    const after = render(MicroCheckStep, { props: { flow: openFlow('done'), onask: () => {} } }).body
    expect(after).toContain('data-testid="check-ask"')

    const forbidden = render(MicroCheckStep, { props: { flow: openFlow('done') } }).body
    expect(forbidden).not.toContain('data-testid="check-ask"')
  })

  it('hides question-ask before verdict and when onask is omitted (Solo or exam), shows it after verdict', () => {
    const topic = topics[0]
    const makeThread = (done: boolean) => {
      const th = new LessonThread('t-sine', topic)
      th.session = fakeSession(done)
      return th
    }

    const before = render(Question, { props: { topic, thread: makeThread(false), next: null, onask: () => {} } }).body
    expect(before).not.toContain('data-testid="question-ask"')

    const after = render(Question, { props: { topic, thread: makeThread(true), next: null, onask: () => {} } }).body
    expect(after).toContain('data-testid="question-ask"')

    const forbidden = render(Question, { props: { topic, thread: makeThread(true), next: null } }).body
    expect(forbidden).not.toContain('data-testid="question-ask"')
  })
})
