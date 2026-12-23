// The offline script of the built-in topics: its chips answer honestly, the sine dialogue
// moves the wheel with valid whole angles, it reads no Cyrillic, remembers the thread and
// leaves the caller's context untouched.
import { describe, expect, it } from 'vitest'
import { topics, type Topic } from '../../lib/demo'
import { locale, t } from '../../lib/i18n'
import { freshMemory, type Fact } from './talk/tutor'
import { offlineChips, offlineReply, type OfflineContext } from './offline'
import { sceneTarget, type SceneBlock } from './visuals/scene'

/** Stands in for the core's board in these tests only; the page reads the core. */
const facts = (angle: number): Fact => {
  const r = (angle * Math.PI) / 180
  const snap = (v: number) => (Math.abs(v - Math.round(v * 2) / 2) < 1e-9 ? Math.round(v * 2) / 2 : v)
  return { x: snap(Math.cos(r)), y: snap(Math.sin(r)) }
}

function contextFor(topic: Topic, over: Partial<OfflineContext> = {}): OfflineContext {
  return {
    topic,
    value: topic.range.start,
    readout: 'θ = 55° · sin θ = 0.819',
    memory: freshMemory(),
    lens: null,
    earlier: [],
    facts,
    ...over,
  }
}

function freeze<T>(value: T): T {
  if (value && typeof value === 'object') {
    Object.freeze(value)
    const record = value as Record<string, unknown>
    for (const key of Object.keys(record)) freeze(record[key])
  }
  return value
}

const CHIP_LABEL = {
  start: t('lesson.offline.chip.start'),
  negative: t('lesson.offline.chip.negative'),
  turn: t('lesson.offline.chip.turn'),
  same: t('lesson.offline.chip.same'),
  cosine: t('lesson.offline.chip.cosine'),
  reading: t('lesson.offline.chip.reading'),
  explore: t('lesson.offline.chip.explore'),
  task: t('lesson.offline.chip.task'),
} as const

type ChipId = keyof typeof CHIP_LABEL

const SINE_CHIPS: readonly ChipId[] = ['start', 'negative', 'turn', 'same', 'cosine', 'task']
const OTHER_CHIPS: readonly ChipId[] = ['start', 'reading', 'explore', 'task']

function expectScene(block: SceneBlock) {
  expect(block.kind).toBe('scene_update')
  expect(block.scene).toBe('unit_circle')
  expect(block.params.length).toBe(1)
  const numbers = [...block.params, ...(block.start !== undefined ? [block.start] : []), ...(block.target !== undefined ? [block.target] : []), ...block.marks]
  for (const n of numbers) {
    expect(Number.isInteger(n), String(n)).toBe(true)
    expect(n).toBeGreaterThanOrEqual(0)
    expect(n).toBeLessThanOrEqual(360)
  }
  expect(sceneTarget('sine', block)).not.toBeNull()
}

describe('offline tutor', () => {
  it('answers its Russian chips as it answers the English ones', () => {
    const intents = (topic: Topic) => offlineChips(topic, null).map((c) => offlineReply(c.label, contextFor(topic)).intent)
    for (const topic of topics) {
      const english = intents(topic)
      locale.set('ru')
      try {
        expect(offlineChips(topic, null)[0]!.label).toMatch(/[а-я]/)
        expect(intents(topic), topic.id).toEqual(english)
        expect(english).not.toContain('language')
      } finally {
        locale.set('auto')
      }
    }
  })

  for (const topic of topics) {
    it(`answers every chip of ${topic.id}`, () => {
      const ids = topic.id === 'sine' ? SINE_CHIPS : OTHER_CHIPS
      for (const id of ids) {
        const reply = offlineReply(CHIP_LABEL[id], freeze(contextFor(topic)))
        expect(reply.intent, `${topic.id}/${id}`).not.toBe('unknown')
        expect(reply.intent, `${topic.id}/${id}`).not.toBe('language')
        expect(reply.text.trim().length, `${topic.id}/${id}`).toBeGreaterThan(0)
        expect(reply.task, `${topic.id}/${id}`).toBe(id === 'task')
        if (reply.scene) expectScene(reply.scene)
      }
    })
  }

  it('offers two to four chips and leaves out the one just asked', () => {
    for (const topic of topics) {
      const chips = offlineChips(topic, null)
      expect(chips.length).toBeGreaterThanOrEqual(2)
      expect(chips.length).toBeLessThanOrEqual(4)
      for (const chip of chips) expect(chip.label).toBe(CHIP_LABEL[chip.id as ChipId])
      const ids = topic.id === 'sine' ? SINE_CHIPS : OTHER_CHIPS
      for (const id of ids) {
        const reply = offlineReply(CHIP_LABEL[id], contextFor(topic))
        const after = offlineChips(topic, reply.intent)
        expect(after.length, `${topic.id}/${id}`).toBeGreaterThanOrEqual(2)
        expect(after.length, `${topic.id}/${id}`).toBeLessThanOrEqual(4)
        expect(
          after.some((chip) => chip.id === id),
          `${topic.id}/${id} after ${reply.intent}`,
        ).toBe(false)
      }
    }
  })

  it('answers the plain intents of the six non-sine topics', () => {
    const topic = topics.find((x) => x.id === 'ohm')!
    const c = contextFor(topic, { readout: 'U = 8 V · I = 2 A' })
    expect(offlineReply(CHIP_LABEL.start, c).text).toBe(topic.explain)
    expect(offlineReply(CHIP_LABEL.reading, c).text).toBe(`${t('lesson.offline.reading', { readout: c.readout })} ${t('lesson.cue.ohm')}`)
    expect(offlineReply(CHIP_LABEL.explore, c).text).toBe(t('lesson.cue.ohm'))
    expect(offlineReply(CHIP_LABEL.task, c)).toMatchObject({ text: t('lesson.offline.task'), task: true, scene: null })
    expect(offlineReply('Why?', c).intent).toBe('explain')
    expect(offlineReply('what is the value', c).intent).toBe('reading')
    expect(offlineReply('explore', c).intent).toBe('explore')
    expect(offlineReply('quiz me', c).intent).toBe('task')
    expect(offlineReply('what is the weather', c)).toMatchObject({ intent: 'unknown', text: t('lesson.offline.unknown'), scene: null, task: false })
  })

  it('says it reads only English for text in a non-Latin script', () => {
    for (const topic of topics) {
      const c = freeze(contextFor(topic))
      const before = JSON.stringify(c.memory)
      const reply = offlineReply('Почему синус бывает отрицательным?', c)
      expect(reply.intent, topic.id).toBe('language')
      expect(reply.text, topic.id).toBe(t('lesson.offline.language'))
      expect(reply.scene, topic.id).toBeNull()
      expect(reply.task, topic.id).toBe(false)
      expect(JSON.stringify(c.memory), topic.id).toBe(before)
    }
  })

  it('answers a greeting or empty words honestly', () => {
    for (const topic of topics) {
      for (const text of ['', '   ', 'hello', 'Hi there!', '???']) {
        const reply = offlineReply(text, freeze(contextFor(topic)))
        expect(reply.intent, `${topic.id} ${JSON.stringify(text)}`).toBe('unknown')
        expect(reply.text, `${topic.id} ${JSON.stringify(text)}`).toBe(t('lesson.offline.unknown'))
        expect(reply.scene).toBeNull()
        expect(reply.task).toBe(false)
      }
    }
  })

  it('carries memory from one reply to the next', () => {
    const topic = topics.find((x) => x.id === 'sine')!
    const base = contextFor(topic)
    const cold = offlineReply('why?', freeze({ ...base, memory: freshMemory() }))
    const first = offlineReply(CHIP_LABEL.negative, freeze(base))
    expect(first.intent).toBe('sign')
    expect(first.memory.topic).toBe('below')
    const warm = offlineReply('why?', freeze({ ...base, memory: first.memory }))
    expect(warm.intent).not.toBe(cold.intent)
    expect(warm.intent).toBe('why')
    expect(warm.memory.topic).toBe('below')
    expect(warm.memory.whys.below).toBe(1)
    expect(warm.text).not.toBe(t('lesson.offline.unknown'))
  })

  it('never mutates the context', () => {
    for (const topic of topics) {
      const memory = {
        ...freshMemory(),
        topic: 'compare' as const,
        pair: [30, 150] as [number, number],
        whys: { compare: 1 },
      }
      const c = freeze(
        contextFor(topic, {
          memory,
          lens: topic.id === 'sine' ? 'compare' : null,
          earlier: topic.id === 'sine' ? ['wave'] : [],
        }),
      )
      const before = JSON.stringify(memory)
      for (const text of [CHIP_LABEL.start, CHIP_LABEL.reading, 'why?', 'hello', 'Привет']) offlineReply(text, c)
      expect(JSON.stringify(memory), topic.id).toBe(before)
      expect(c.earlier, topic.id).toEqual(topic.id === 'sine' ? ['wave'] : [])
    }
  })

  it('handles a very long message', () => {
    for (const topic of topics) {
      const reply = offlineReply('a'.repeat(4000), freeze(contextFor(topic)))
      expect(reply.text.length, topic.id).toBeGreaterThan(0)
      expect(reply.scene, topic.id).toBeNull()
      expect(reply.task, topic.id).toBe(false)
    }
    const topic = topics.find((x) => x.id === 'parabola')!
    const c = contextFor(topic)
    const reply = offlineReply(`${CHIP_LABEL.reading} ${'x'.repeat(4000)}`, c)
    expect(reply.intent).toBe('reading')
    expect(reply.text).toContain(c.readout)
  })

  it('handles an angle outside one turn', () => {
    const sine = topics.find((x) => x.id === 'sine')!
    for (const text of ['What about 370°?', 'What about −30°?', 'sin 370']) {
      const reply = offlineReply(text, freeze(contextFor(sine)))
      expect(reply.intent, text).not.toBe('language')
      expect(reply.scene, text).toBeNull()
      expect(reply.text.length, text).toBeGreaterThan(0)
    }
    for (const value of [370, -30]) {
      const reply = offlineReply('What about here?', freeze(contextFor(sine, { value })))
      expect(reply.text.length, String(value)).toBeGreaterThan(0)
      expect(reply.scene, String(value)).not.toBeNull()
      if (reply.scene) expectScene(reply.scene)
    }
  })
})
