import { beforeEach, describe, expect, it } from 'vitest'
import { freshData, solveTopic } from '../data/core.fixture'
import type { WebPort } from './webstore'
import { content } from './content'

describe('content source', () => {
  let port: WebPort
  beforeEach(async () => {
    ;({ port } = await freshData())
  })

  it('carries no answer keys: grading is the core’s', () => {
    for (const t of content.topics()) {
      for (const key of ['correct', 'choices', 'wrong', 'answer', 'reason']) expect(t, `${t.id}.${key}`).not.toHaveProperty(key)
      expect(content.lesson(t.id)).not.toHaveProperty('wrong')
    }
  })
  it('has three subjects, seven topics and a thread per topic', () => {
    expect(content.subjects().map((s) => s.name)).toEqual(['Mathematics', 'Physics', 'Computer science'])
    expect(content.topics()).toHaveLength(7)
    for (const th of content.threads()) expect(content.topic(th.topic), th.id).toBeDefined()
  })
  it('loads the twenty skills in five groups', () => {
    expect(content.skills()).toHaveLength(20)
    expect(['0', '1', '2', '3', '4'].map((g) => content.skills(g as '0').length)).toEqual([4, 4, 5, 4, 3])
  })
  it('keeps start values inside each scene range', () => {
    for (const t of content.topics()) {
      expect(t.range.start, t.id).toBeGreaterThanOrEqual(t.range.min)
      expect(t.range.start, t.id).toBeLessThanOrEqual(t.range.max)
    }
  })
  it('counts evidence from the core’s receipts, and a thread has no time before it is used', async () => {
    expect(content.topicEvidence('ohm')).toMatchObject({ stepsDone: 0, attempts: 0 })
    expect(content.threads().find((t) => t.topic === 'ohm')?.updatedUtc).toBeNull()
    await solveTopic(port, 'ohm', 2)
    const ev = content.topicEvidence('ohm')
    expect(ev.stepsDone).toBe(2)
    expect(ev.stepsTotal).toBe(5)
    expect(ev.attempts).toBe(2)
    expect(content.threads().find((t) => t.topic === 'ohm')?.updatedUtc).toBeTypeOf('number')
  })
})
