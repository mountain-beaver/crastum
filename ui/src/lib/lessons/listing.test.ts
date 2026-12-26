import { describe, expect, it } from 'vitest'
import { CATALOGUE, extraSubjects, lessonByTitle, lessonsIn } from './listing'
import { LESSON_IDS, lessonOf, lessonOfThread } from './registry'

describe('lesson listing', () => {
  it('puts every registered lesson into exactly one group', () => {
    const groups = [...Object.values(CATALOGUE), ...extraSubjects()]
    const listed = groups.flatMap(lessonsIn)
    expect([...listed].sort()).toEqual([...LESSON_IDS].sort())
  })

  it('finds a lesson by its exact title in either language, whatever the case and spacing', () => {
    for (const id of LESSON_IDS) {
      const { title } = lessonOf(id)
      expect(lessonByTitle(title.en)).toBe(id)
      expect(lessonByTitle(`  ${title.ru!.toUpperCase()}  `)).toBe(id)
    }
    expect(lessonByTitle('derivative')).toBeNull()
    expect(lessonByTitle('')).toBeNull()
  })

  it('knows the thread of a lesson from other threads', () => {
    for (const id of LESSON_IDS) expect(lessonOfThread(`t-${id}`)).toBe(id)
    expect(lessonOfThread('t-sine')).toBeNull()
    expect(lessonOfThread('u-derivative')).toBeNull()
    expect(lessonOfThread('derivative')).toBeNull()
    expect(lessonOfThread(null)).toBeNull()
  })
})
