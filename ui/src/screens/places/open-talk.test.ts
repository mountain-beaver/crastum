// @vitest-environment jsdom
// openTalkAbout and consumeAttachRequest: one-time excerpt request, consumption only in its own
// topic, replacement with Undo, forgetting on missing/other topic, and skipping under Solo/exam.
import { afterEach, describe, expect, it, vi } from 'vitest'
import { content } from '../../lib/bridge/content'
import { router } from '../../lib/router/router.svelte'
import { toast } from '../../lib/ui/toast.svelte'
import { consumeAttachRequest } from '../lesson/lesson-page.svelte'
import { lessonRequest, lessonThread, resetLessonThreads, type Attachment } from '../lesson/state.svelte'
import { openTalkAbout } from './open-talk'

const att: Attachment = { kind: 'excerpt', label: 'Ohm’s law', text: 'Task: Ohm’s law' }
const prevAtt: Attachment = { kind: 'excerpt', label: 'Old', text: 'Previous excerpt' }
const threads = () => content.threads().filter((th) => th.topic !== null)

afterEach(() => {
  lessonRequest.attach = null
  lessonRequest.notesFor = null
  resetLessonThreads()
  if (toast.status) toast.dismiss(toast.status.id)
  if (toast.alert) toast.dismiss(toast.alert.id)
})

describe('openTalkAbout', () => {
  it('forgets the request when the topic does not open or opens as a course page', () => {
    router.go('start')
    openTalkAbout('u-missing-thread', att)
    expect(router.area).toBe('start')
    expect(lessonRequest.attach).toBeNull()

    // Built-in interactive lesson opens in `course`, which has no composer.
    openTalkAbout('t-derivative', att)
    expect(router.area).toBe('course')
    expect(lessonRequest.attach).toBeNull()
  })

  it('attaches once when that topic opens and is loaded, never twice', () => {
    const [first] = threads()
    const th = lessonThread(first.id, content.topic(first.topic) ?? null)
    th.mode = 'explain'
    th.attachment = prevAtt

    openTalkAbout(first.id, att)
    expect(router.area).toBe('lesson')
    expect(router.threadId).toBe(first.id)
    expect(lessonRequest.attach).toEqual({ threadId: first.id, attachment: att })

    const attach = vi.fn((next: Attachment) => {
      th.attachment = next
    })

    // Waits until the thread finishes loading (so Solo mode / session is known).
    expect(consumeAttachRequest(th, true, attach)).toBe(false)
    expect(attach).not.toHaveBeenCalled()
    expect(lessonRequest.attach).not.toBeNull()

    // Once loaded, consumes once and attaches.
    th.loaded = true
    expect(consumeAttachRequest(th, true, attach)).toBe(true)
    expect(attach).toHaveBeenCalledTimes(1)
    expect(attach).toHaveBeenCalledWith(att)
    expect(th.attachment).toEqual(att)
    expect(th.messages).toHaveLength(0)
    expect(lessonRequest.attach).toBeNull()

    // Calling again does nothing.
    expect(consumeAttachRequest(th, true, attach)).toBe(false)
    expect(attach).toHaveBeenCalledTimes(1)
  })

  it('forgets a request meant for another topic and never attaches it there', () => {
    const [first, second] = threads()
    const th1 = lessonThread(first.id, content.topic(first.topic) ?? null)
    const th2 = lessonThread(second.id, content.topic(second.topic) ?? null)
    th1.loaded = true
    th2.loaded = true

    lessonRequest.attach = { threadId: second.id, attachment: att }
    const attach = vi.fn()

    expect(consumeAttachRequest(th1, true, attach)).toBe(false)
    expect(lessonRequest.attach).toBeNull()
    expect(attach).not.toHaveBeenCalled()

    // Even if the second topic opens later, the forgotten request does not attach.
    expect(consumeAttachRequest(th2, true, attach)).toBe(false)
    expect(attach).not.toHaveBeenCalled()
  })

  it('opens the topic without attaching when Solo mode, a Solo task, or an exam forbids the tutor', () => {
    const [first, second] = threads()
    const th1 = lessonThread(first.id, content.topic(first.topic) ?? null)
    th1.loaded = true
    th1.mode = 'solo'

    const attach = vi.fn()
    openTalkAbout(first.id, att)
    expect(router.threadId).toBe(first.id)
    // canAsk = false (Solo or exam open).
    expect(consumeAttachRequest(th1, false, attach)).toBe(false)
    expect(lessonRequest.attach).toBeNull()
    expect(attach).not.toHaveBeenCalled()

    // Open Solo task session also forbids attaching even if canAsk were true.
    const th2 = lessonThread(second.id, content.topic(second.topic) ?? null)
    th2.loaded = true
    th2.mode = 'explain'
    th2.session = { view: { mode: 'solo', phase: 'ask' } } as unknown as typeof th2.session

    openTalkAbout(second.id, att)
    expect(router.threadId).toBe(second.id)
    expect(consumeAttachRequest(th2, true, attach)).toBe(false)
    expect(lessonRequest.attach).toBeNull()
    expect(attach).not.toHaveBeenCalled()
  })
})
