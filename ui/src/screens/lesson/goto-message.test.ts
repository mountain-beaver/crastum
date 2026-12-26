import { beforeEach, describe, expect, it } from 'vitest'
import { consumeMessageRequest } from './lesson-page.svelte'
import { lessonRequest, lessonThread, resetLessonThreads } from './state.svelte'

describe('consumeMessageRequest', () => {
  beforeEach(() => {
    resetLessonThreads()
    lessonRequest.message = null
    lessonRequest.attach = null
    lessonRequest.notesFor = null
  })

  it('waits until the target thread is loaded, then consumes the request once', () => {
    const th = lessonThread('t-1', null)
    lessonRequest.message = { threadId: 't-1', messageId: 'm-42' }

    // Not loaded yet: keep the request intact.
    expect(consumeMessageRequest(th)).toBeNull()
    expect(lessonRequest.message).toEqual({ threadId: 't-1', messageId: 'm-42' })

    // Once loaded: return messageId and clear the one-time request.
    th.loaded = true
    expect(consumeMessageRequest(th)).toBe('m-42')
    expect(lessonRequest.message).toBeNull()

    // Calling again returns null (consumed once).
    expect(consumeMessageRequest(th)).toBeNull()
  })

  it('clears a stale request aimed at another thread', () => {
    const th = lessonThread('t-other', null)
    th.loaded = true
    lessonRequest.message = { threadId: 't-1', messageId: 'm-42' }

    expect(consumeMessageRequest(th)).toBeNull()
    expect(lessonRequest.message).toBeNull()
  })
})
