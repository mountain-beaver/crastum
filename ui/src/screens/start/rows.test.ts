import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import { freshData } from '../../lib/data/core.fixture'
import { locale } from '../../lib/i18n'
import { exampleGoal } from '../plan/goals'
import { planStep } from './next'
import { READY_ROWS, ownRows, pictureKey, pictureOf, pictureOfThread, readyGroups, type Own } from './rows'

beforeEach(async () => {
  await freshData()
})
afterEach(() => locale.set('en'))

const none: Own = { due: 0, dueSubjects: [], planned: null, resume: null, openReview: () => {}, openPlanned: () => {} }

describe('the pictures of the stage', () => {
  it('draws a model and composes the rest from the subject', () => {
    expect(pictureOf('ohm')).toEqual({ model: 'ohm', place: 'physics' })
    expect(pictureOf('solids')).toEqual({ model: 'solids', place: 'mathematics' })
    expect(pictureOf('derivative')).toEqual({ mark: 'sigma', place: 'mathematics' })
    expect(pictureOf('gradient-descent')).toEqual({ mark: 'brain', place: 'ai' })
    expect(pictureOfThread('t-sine')).toMatchObject({ model: 'sine' })
    expect(pictureOfThread('t-derivative')).toMatchObject({ mark: 'sigma' })
  })

  it('has none for what has no topic, and one key for the lessons of a subject', () => {
    expect(pictureOf('u-own')).toBeNull()
    expect(pictureOfThread('t-gone')).toBeNull()
    expect(pictureKey(pictureOf('derivative')!)).toBe(pictureKey(pictureOf('integral')!))
    expect(pictureKey(pictureOf('sine')!)).not.toBe(pictureKey(pictureOf('parabola')!))
  })
})

describe('the ready rows', () => {
  it('lists every subject with at most five rows, the drawn topics first', () => {
    const groups = readyGroups()
    expect(groups.map((g) => g.place)).toEqual(['mathematics', 'physics', 'computing', 'ai'])
    for (const g of groups) {
      expect(g.rows.length).toBeGreaterThan(0)
      expect(g.rows.length).toBeLessThanOrEqual(READY_ROWS)
    }
    expect(groups[0].rows.map((r) => r.id).slice(0, 3)).toEqual(['sine', 'parabola', 'slope'])
    expect(groups[1].rows.map((r) => r.id)).toEqual(['harmonic', 'ohm'])
  })

  it('always lists the next step of the plan and names rows in the language on screen', () => {
    expect(readyGroups('solids')[0].rows.map((r) => r.id)).toContain('solids')
    locale.set('ru')
    const derivative = readyGroups()[0].rows.find((r) => r.id === 'derivative')!
    expect([derivative.kind, derivative.title]).toEqual(['lesson', 'Производная как наклон'])
  })
})

describe('the learner’s own rows', () => {
  it('are none on a first run', () => {
    expect(ownRows(none)).toEqual([])
  })

  it('come in order: review, next step, resume', () => {
    const planned = planStep([], '', exampleGoal([], []), true)!
    const resume = {
      thread: { id: 't-ohm', updatedUtc: 1 },
      title: 'Ohm’s law',
      when: '5m',
      datetime: '2026-01-01T00:00:00.000Z',
      state: 'Question open',
      open: () => {},
    }
    const rows = ownRows({ ...none, due: 5, dueSubjects: ['physics'], planned, resume })
    expect(rows.map((r) => r.kind)).toEqual(['review', 'next', 'resume'])
    expect(rows[0]).toMatchObject({ detail: '5 tasks · about 3 min', picture: null, subjects: ['physics'] })
    expect(rows[1]).toMatchObject({ title: planned.step.title, detail: 'Next in your plan' })
    expect(rows[1].picture).toEqual(pictureOf(planned.step.id))
    expect(rows[2]).toMatchObject({ place: 'physics', detail: 'Continue · Question open', when: { text: '5m' } })
  })

  it('keeps the last picture for a topic of one’s own', () => {
    const resume = { thread: { id: 'u-1', updatedUtc: null }, title: 'Mine', when: '', datetime: '', state: 'Your topic', open: () => {} }
    const [row] = ownRows({ ...none, resume })
    expect(row.picture).toBeNull()
    expect(row.when).toBeUndefined()
  })
})
