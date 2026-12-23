// What a sync brings to an open lesson: nothing typed is lost, and a text from another
// computer is shown or kept, never written over.
import { beforeEach, describe, expect, it } from 'vitest'
import type { Note } from '../../lib/bridge/wire'
import type { WebPort } from '../../lib/bridge/webstore'
import { data } from '../../lib/data/app.svelte'
import { freshData } from '../../lib/data/core.fixture'
import { mergeChat, showPulled } from './pulled'
import { loadOwn, storeNote } from './session'
import { lessonThread, resetLessonThreads, type ChatMessage, type LessonThread } from './state.svelte'

let port: WebPort
let th: LessonThread
let n = 0
const SEPARATOR = '\n\n--- other version ---\n\n'
const changed = (over: object) => ({ threads: [], notes: [], reviews: false, settings: false, all: false, ...over })

beforeEach(async () => {
  ;({ port } = await freshData())
  resetLessonThreads()
  const id = `u-pulled-${++n}`
  await data.createOwn(id, 'Atoms')
  th = lessonThread(id, null)
  await loadOwn(th)
})

const say = (id: string, body: string) => port.messageAppend({ id, thread_id: th.id, kind: 'learner', body, attachment: null, status: 'complete' })
/** Another computer's note arrives in the store. */
const arrive = (body: string) => port.noteSave({ id: `n-${th.id}`, thread_id: th.id, body })

describe('notes under a sync', () => {
  it('shows a note that arrived, and keeps what is being typed', async () => {
    await arrive('from there')
    await showPulled(changed({ notes: [`n-${th.id}`] }))
    expect(th.notes).toBe('from there')
    th.notes = 'from there, and mine'
    await arrive('changed again there')
    await showPulled(changed({ notes: [`n-${th.id}`] }))
    expect(th.notes).toBe('from there, and mine')
    expect(th.noteBase).toBe('from there')
  })

  it('sends the text it started from, and shows both texts the host returns', async () => {
    const real = port.noteSave
    const seen: (string | undefined)[] = []
    port.noteSave = async (r) => {
      seen.push(r.base)
      const body = r.base === 'mine' ? r.body : `${r.body}${SEPARATOR}theirs`
      return real({ ...r, body })
    }
    th.notes = 'mine'
    await storeNote(th)
    expect(th.notes).toBe(`mine${SEPARATOR}theirs`)
    expect(th.noteBase).toBe(th.notes)
    th.notes += '!'
    await storeNote(th)
    expect(seen).toEqual(['', `mine${SEPARATOR}theirs`])
  })

  it('saves one after another, each over what the one before left', async () => {
    const seen: [string | undefined, string][] = []
    port.noteSave = async (r) => {
      seen.push([r.base, r.body])
      await Promise.resolve()
      return { id: r.id, topic: null, thread_id: th.id, body: r.body, updated_utc: 1 } satisfies Note
    }
    th.notes = 'a'
    const first = storeNote(th)
    await Promise.resolve()
    await Promise.resolve()
    th.notes = 'ab'
    await Promise.all([first, storeNote(th)])
    expect(seen.at(-1)).toEqual(['a', 'ab'])
    expect(th.noteBase).toBe('ab')
  })

  it('brings back a text that the learner had not seen when the note was emptied', async () => {
    th.notes = 'mine'
    await storeNote(th)
    port.noteDelete = async (r) => {
      expect(r.base).toBe('mine')
      return { id: r.note_id, topic: null, thread_id: th.id, body: 'theirs', updated_utc: 2 }
    }
    th.notes = ''
    await storeNote(th)
    expect([th.notes, th.noteBase]).toEqual(['theirs', 'theirs'])
    expect(data.noteOf(th.id)?.body).toBe('theirs')
  })
})

describe('the conversation under a sync', () => {
  it('puts arrived messages in their place and leaves a running reply alone', async () => {
    await say('m-1', 'first')
    await showPulled(changed({ threads: [th.id] }))
    expect(th.messages.map((m) => m.text)).toEqual(['first'])
    const running: ChatMessage = { id: 'c-1', role: 'tutor', text: 'so far' }
    th.messages.push(running)
    const live = th.messages[1]
    await say('m-2', 'from there')
    await showPulled(changed({ threads: [th.id] }))
    expect(th.messages.map((m) => m.id)).toEqual(['m-1', 'm-2', 'c-1'])
    live.text += ' and more'
    expect(th.messages[2].text).toBe('so far and more')
  })

  it('changes nothing when nothing of the topic changed', async () => {
    await say('m-1', 'first')
    await showPulled(changed({ all: true }))
    const before = th.messages
    mergeChat(th)
    expect(th.messages).toBe(before)
  })

  it('forgets a topic that was deleted on another computer', async () => {
    await port.threadDelete({ thread_id: th.id })
    await showPulled(changed({ threads: [th.id] }))
    expect(data.threadSummary(th.id)).toBeUndefined()
    expect(data.details[th.id]).toBeUndefined()
  })
})
