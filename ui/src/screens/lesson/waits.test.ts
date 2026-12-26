// "The tutor waits" (D-116): only a complete Guided reply that ends with a question.
import { describe, expect, it } from 'vitest'
import type { ChatMessage, ChatTurn } from './state.svelte'
import { endsWithQuestion, tutorWaits } from './waits'

const reply = (text: string, over: Partial<ChatTurn> = {}): ChatMessage => ({
  id: 'm.a',
  role: 'tutor',
  text,
  chat: { state: 'done', code: null, label: 'L · m', visuals: [], summary: null, truncated: false, ...over },
})

describe('endsWithQuestion', () => {
  it.each([
    ['A short idea. What do you expect at 90 degrees?'],
    ['Короткая мысль. Что будет при 90 градусах?'],
    ['Think about it.\n\n**What changes first?**'],
    ['_Что изменится первым?_  \n'],
    ['(Why would that be?)'],
    ['Спроси себя: «почему так?»'],
    ['He asked "why?"'],
    ['Where is [[1:the height]] largest, and [[2:why?]]'],
    ['What is $x$ when $2x = 4$?'],
    ['Read [this](https://example.org/a?b=1) and tell me: [why?](https://example.org)'],
    ['```\nx = 1\n```\n\nWhat does it print?'],
  ])('is a question: %s', (text) => {
    expect(endsWithQuestion(text)).toBe(true)
  })

  it.each([
    ['Why does it happen? Because the height is the sine.'],
    ['Почему так? Потому что это синус.'],
    ['What does this print?\n\n```js\nconsole.log(a ? b : c)\n```'],
    ['Look:\n\n~~~\nwhy?\n~~~\n'],
    ['An open block:\n\n```\nis it done?'],
    ['The answer is `x ?`'],
    ['See https://example.org/search?'.concat(' for more.')],
    [''],
    ['???\n\nDone.'],
  ])('is not a question: %s', (text) => {
    expect(endsWithQuestion(text)).toBe(false)
  })
})

describe('tutorWaits', () => {
  const asks = 'What do you think?'

  it('waits after a complete Guided reply that asks', () => {
    expect(tutorWaits('guided', reply(asks))).toBe(true)
  })

  it('does not wait in other modes', () => {
    expect(tutorWaits('explain', reply(asks))).toBe(false)
    expect(tutorWaits('solo', reply(asks))).toBe(false)
  })

  it.each(['sending', 'streaming', 'interrupted', 'failed'] as const)('does not wait after a reply that is %s', (state) => {
    expect(tutorWaits('guided', reply(asks, { state }))).toBe(false)
  })

  it('does not wait after a reply cut at its limit, once the learner wrote, or with no model reply', () => {
    expect(tutorWaits('guided', reply(asks, { truncated: true }))).toBe(false)
    expect(tutorWaits('guided', { id: 'm.q', role: 'learner', text: asks })).toBe(false)
    expect(tutorWaits('guided', { id: 'm.o', role: 'tutor', text: asks, offline: { intent: '', visuals: [] } })).toBe(false)
    expect(tutorWaits('guided', undefined)).toBe(false)
  })
})
