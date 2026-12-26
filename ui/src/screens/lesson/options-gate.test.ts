// Options gate: holds choice options for recall-first prompts, never for option-bound prompts,
// non-choice inputs, exams/lessons by default, or settled verdicts.
import { render } from 'svelte/server'
import { describe, expect, it } from 'vitest'
import type { InputSpec } from '../../lib/bridge/wire'
import { emptyDraft } from '../../lib/data/answer'
import AnswerInput from './AnswerInput.svelte'
import { holdsOptions } from './options-gate'

const options = [
  { key: 'a', text: 'One' },
  { key: 'b', text: 'Two' },
]
const choice: InputSpec = { kind: 'choice', options }

describe('holdsOptions', () => {
  it('holds standalone choice questions across languages', () => {
    expect(holdsOptions(choice, 'What is the capital of France?')).toBe(true)
    expect(holdsOptions(choice, 'Чему равно 7 * 8?')).toBe(true)
    expect(holdsOptions(choice, 'Wie lautet der Artikel von Tisch?')).toBe(true)
    expect(holdsOptions(choice, '¿Cuál es el símbolo químico del oro?')).toBe(true)
    expect(holdsOptions(choice, 'Qual é a capital do Brasil?')).toBe(true)
  })

  it.each([
    ['en', 'Which of these is a prime number?'],
    ['en', 'Which of the following statements is true?'],
    ['en', 'Which option best describes osmosis?'],
    ['ru', 'Какой из вариантов верный?'],
    ['ru', 'Какое утверждение из перечисленных неверно?'],
    ['de', 'Welche der folgenden Aussagen ist richtig?'],
    ['de', 'Welche dieser Zahlen ist eine Primzahl?'],
    ['es', '¿Cuál de las siguientes opciones es correcta?'],
    ['es', '¿Qué afirmación no corresponde al texto?'],
    ['pt-BR', 'Qual das seguintes alternativas está correta?'],
    ['pt-BR', 'Qual destes elementos não pertence ao grupo?'],
  ])('shows options at once for option-bound %s prompt: %s', (_, prompt) => {
    expect(holdsOptions(choice, prompt)).toBe(false)
  })

  it('handles marks and whitespace in prompts, and never holds empty prompts', () => {
    expect(holdsOptions(choice, 'Which of\n  these is *true*?')).toBe(false)
    expect(holdsOptions(choice, '   ')).toBe(false)
  })

  it('returns false for every non-choice input kind', () => {
    const others: InputSpec[] = [
      { kind: 'multi_select', options },
      { kind: 'choice_index', options: 3 },
      { kind: 'boolean' },
      { kind: 'sequence', items: options },
      { kind: 'numeric', unit: null },
      { kind: 'integer' },
      { kind: 'expression', vars: ['x'] },
      { kind: 'text', say: 'word', lang: null },
      { kind: 'scene', scene: 'line' },
      { kind: 'composite', parts: [] },
    ]
    for (const spec of others) {
      expect(holdsOptions(spec, 'What is 2 + 2?')).toBe(false)
    }
  })
})

describe('AnswerInput options gate', () => {
  const html = (props: Partial<{ hold: boolean; shown: boolean; settled: boolean; spec: InputSpec }> = {}) => {
    const spec = props.spec ?? choice
    return render(AnswerInput, {
      props: {
        spec,
        draft: emptyDraft(spec),
        labelledby: 'q',
        ...props,
      },
    }).body
  }

  it('shows options immediately by default (exam and lesson stay unchanged)', () => {
    const out = html()
    expect(out).not.toContain('data-testid="options-open"')
    expect(out).toContain('data-testid="choices"')
  })

  it('renders the quiet open button while hold is true and shown is false', () => {
    const out = html({ hold: true, shown: false })
    expect(out).toContain('data-testid="options-open"')
    expect(out).toContain('Answer in your head, then show the options')
    expect(out).not.toContain('data-testid="choices"')
  })

  it('shows options once opened, and never hides them after a verdict', () => {
    const opened = html({ hold: true, shown: true })
    expect(opened).not.toContain('data-testid="options-open"')
    expect(opened).toContain('data-testid="choices"')

    const settled = html({ hold: true, shown: false, settled: true })
    expect(settled).not.toContain('data-testid="options-open"')
    expect(settled).toContain('data-testid="choices"')
  })

  it('never hides multi_select even if hold is true', () => {
    const out = html({ spec: { kind: 'multi_select', options }, hold: true, shown: false })
    expect(out).not.toContain('data-testid="options-open"')
    expect(out).toContain('data-testid="options"')
  })
})
