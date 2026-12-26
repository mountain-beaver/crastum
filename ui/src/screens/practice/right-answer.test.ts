// The right answer beside a wrong one in Review: the words for every kind of answer, and the
// card itself, which shows nothing before the verdict.
import { render } from 'svelte/server'
import { afterEach, describe, expect, it, vi } from 'vitest'
import type { Answer, InputSpec, QueueEntry, ReviewReceipt } from '../../lib/bridge/wire'
import ReviewCard from './ReviewCard.svelte'
import { rightText, type Answered } from './review.svelte'

const receipt = (expected?: Answer, correct = false) =>
  ({ correct, grade: correct ? 'first_try' : 'not_yet', feedback: { kind: 'wrong_value' }, misconception: null, due_utc: 0, explanation: '', expected }) as unknown as ReviewReceipt

const options = [
  { key: 'a', text: 'der' },
  { key: 'b', text: 'dem' },
  { key: 'c', text: 'den' },
]

const cases: [string, InputSpec, Answer, string][] = [
  ['a word', { kind: 'text', say: 'the article', lang: 'de' }, { kind: 'text', text: 'dem' }, 'dem'],
  ['a number with its unit', { kind: 'numeric', unit: 'A' }, { kind: 'numeric', value: -2.5 }, '−2.5 A'],
  ['a number without one', { kind: 'numeric', unit: null }, { kind: 'numeric', value: 0 }, '0'],
  ['a whole number', { kind: 'integer' }, { kind: 'integer', value: 1024 }, '1024'],
  ['false', { kind: 'boolean' }, { kind: 'boolean', value: false }, 'False'],
  ['a choice', { kind: 'choice', options }, { kind: 'choice', key: 'b' }, 'dem'],
  ['a choice by number', { kind: 'choice_index', options: 3 }, { kind: 'choice', index: 1 }, '2'],
  ['several choices', { kind: 'multi_select', options }, { kind: 'multi_select', keys: ['b', 'c'] }, 'dem, den'],
  ['an order', { kind: 'sequence', items: options }, { kind: 'sequence', keys: ['c', 'a', 'b'] }, 'den → der → dem'],
  ['a formula', { kind: 'expression', vars: ['x'] }, { kind: 'expression', text: '2*x*x + 1' }, '2*x*x + 1'],
]

const entry = (input: InputSpec): QueueEntry =>
  ({ pack: 'gen.t', pack_rev: 1, task: 't', kind: 'review', reason: 'due', variant: 0, pack_title: 'Dativ', task_view: { id: 't', title: 'Artikel', prompt: 'Ich helfe ___ Mann.', input } }) as unknown as QueueEntry

const card = (input: InputSpec, done: Answered | null) =>
  render(ReviewCard, { props: { item: entry(input), done, last: true, spread: false, explain: false, onnext: () => {} } }).body.replace(/<!--.*?-->/g, '')

describe('rightText', () => {
  it.each(cases)('reads %s', (_, input, expected, shown) => {
    expect(rightText(receipt(expected), input)).toBe(shown)
  })

  it('has nothing to say for a right answer or a receipt without one', () => {
    const input: InputSpec = { kind: 'integer' }
    expect(rightText(receipt({ kind: 'integer', value: 1 }, true), input)).toBe('')
    expect(rightText(receipt(), input)).toBe('')
  })
})

describe('the Review card', () => {
  const input: InputSpec = { kind: 'choice', options }
  const done = (r: ReviewReceipt): Answered => ({ item: entry(input), receipt: r, answer: { kind: 'choice', key: 'a' } })

  it('shows the own answer and beside it the right one after a miss', () => {
    const out = card(input, done(receipt({ kind: 'choice', key: 'b' })))
    expect(out).toContain('You answered: der')
    expect(out).toMatch(/data-testid="review-right"[^>]*><span[^>]*>Answer<\/span> <strong[^>]*>dem<\/strong>/)
  })

  it('shows no right answer before the verdict, after a hit or without one', () => {
    expect(card(input, null)).not.toContain('review-right')
    expect(card(input, done(receipt({ kind: 'choice', key: 'b' }, true)))).not.toContain('review-right')
    expect(card(input, done(receipt()))).not.toContain('review-right')
  })

  it('writes markup of an accepted answer as text', () => {
    const text: InputSpec = { kind: 'text', say: 'the tag', lang: null }
    const item: Answered = { item: entry(text), receipt: receipt({ kind: 'text', text: '<img src=x>' }), answer: { kind: 'text', text: 'p' } }
    expect(card(text, item)).not.toContain('<img')
  })

  it('shows task menu in the header before and after the answer, and I don’t know while options are closed', () => {
    const before = card(input, null)
    expect(before).toContain('data-testid="task-menu"')
    expect(before).toContain('data-testid="options-open"')
    expect(before).toContain('data-testid="review-unknown"')
    const after = card(input, done(receipt({ kind: 'choice', key: 'b' })))
    expect(after).toContain('data-testid="task-menu"')
  })

  afterEach(() => vi.unstubAllGlobals())

  it('renders a calm verdict for not_known with right answer, explanation and no repair line', () => {
    vi.stubGlobal('cancelAnimationFrame', () => {})
    const r = {
      correct: false,
      grade: 'not_yet',
      feedback: { kind: 'not_known' },
      misconception: null,
      due_utc: 0,
      explanation: 'Dative masculine takes dem.',
      expected: { kind: 'choice', key: 'b' },
    } as unknown as ReviewReceipt
    const out = card(input, { item: entry(input), receipt: r, answer: { kind: 'unknown' } })
    expect(out).toContain('data-testid="review-right"')
    expect(out).toContain('dem')
    expect(out).toContain('data-testid="review-explanation"')
    expect(out).not.toContain('data-testid="review-repair"')
    expect(out).not.toContain('What went wrong')
    expect(out).not.toContain('Not yet.')
    expect(out).toContain('I don’t know')
  })
})
