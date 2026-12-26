// The markup of "Just explain" (D-116) and of the sent context: the button stands under a reply
// that waits and replaces the check offer there; what was told about the learner is shown as
// text. When the tutor waits is in waits.test.ts, what the button sends in chat.test.ts.
import { render } from 'svelte/server'
import { describe, expect, it, vi } from 'vitest'
import type { ContextSummary } from '../../lib/bridge/chat'
import ContextRows from './ContextRows.svelte'
import { Portions } from './portions.svelte'
import ConversationList from './ConversationList.svelte'
import type { LessonPage } from './lesson-page.svelte'
import { infoRows } from './reply-info'
import { LessonThread } from './state.svelte'

// RichText cancels its next frame when it goes, on the server too.
vi.stubGlobal('cancelAnimationFrame', () => undefined)

function conversation(waits: boolean): string {
  const thread = new LessonThread('t-wait', null)
  thread.mode = 'guided'
  thread.messages = [
    { id: 'm.q', role: 'learner', text: 'Why?' },
    { id: 'm.a', role: 'tutor', text: 'What do you expect?', chat: { state: 'done', code: null, label: 'L · m', visuals: [], summary: null, truncated: false } },
  ]
  const talk = { flow: { stopping: false }, waits, lastMessage: thread.messages[1], waiting: null, phase: 'idle', announced: 0, canCheck: true, checking: false, noModel: false }
  const page = { talk, topic: undefined, own: undefined, portions: new Portions() } as unknown as LessonPage
  return render(ConversationList, { props: { page, thread } }).body
}

describe('Just explain', () => {
  it('is a button under the reply that waits, above its actions', () => {
    const out = conversation(true)
    expect(out).toMatch(/<button[^>]*type="button"[^>]*data-testid="just-explain"[^>]*>.*?Just explain/s)
    expect(out.indexOf('data-testid="just-explain"')).toBeLessThan(out.indexOf('data-testid="message-actions"'))
    expect(out).not.toMatch(/data-testid="just-explain"[^>]*(disabled|tabindex)/)
  })

  it('is not there when the tutor does not wait', () => {
    expect(conversation(false)).not.toContain('just-explain')
  })
})

describe('the sent context', () => {
  const summary: ContextSummary = {
    provider: 'ollama', provider_label: 'L', model: 'm', mode: 'guided', history_turns: 0, sent_chars: 10, attachment: null, scene: false,
    input_tokens: 1, output_tokens: 1, cost: { kind: 'local' },
    learner: { missed: [{ name: '<img src=x onerror=alert(1)>', answer: '7' }], holds: ['Unit circle'] },
  }

  it('lists the mistakes and what holds, as text', () => {
    const out = render(ContextRows, { props: { rows: infoRows(summary, 'L · m') } }).body
    expect(out).toContain('Recent mistakes')
    expect(out).toContain('&lt;img src=x onerror=alert(1)>: you answered 7')
    expect(out).toContain('What holds')
    expect(out).toContain('Unit circle')
    expect(out).not.toContain('<img')
  })
})
