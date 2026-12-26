import { beforeEach, describe, expect, it } from 'vitest'
import { content } from '../../lib/bridge/content'
import { lessonThread, resetLessonThreads } from '../lesson/state.svelte'
import { labThread } from './memory'

const topic = content.topic('parabola')!

describe('lab memory', () => {
  beforeEach(resetLessonThreads)

  it('keeps a topic model where the learner left it, apart from the lesson', () => {
    const first = labThread(topic)
    expect(first.value).toBe(topic.range.start)
    first.value = 2
    expect(labThread(topic).value).toBe(2)
    expect(lessonThread('t-parabola', topic).value).toBe(topic.range.start)
  })

  it('starts over after a restore', () => {
    labThread(topic).value = 2
    resetLessonThreads()
    expect(labThread(topic).value).toBe(topic.range.start)
  })
})
