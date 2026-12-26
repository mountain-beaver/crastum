import { afterEach, describe, expect, it } from 'vitest'
import { content } from '../bridge/content'
import { locale } from '../i18n'
import { knownTitle, topicTitle } from './topic-title'

describe('topic title', () => {
  afterEach(() => locale.set('auto'))

  it('names every built-in lesson as the catalogue does in English', () => {
    for (const tp of content.topics()) expect(topicTitle(tp.id)).toBe(tp.title)
  })
  it('names a built-in lesson in the interface language', () => {
    locale.set('ru')
    expect(topicTitle('ohm')).toBe('Закон Ома')
    expect(knownTitle('Slope of a line')).toBe('Наклон прямой')
    expect(content.threadTitle(content.threads().find((th) => th.topic === 'sine')!)).toBe('Синус и окружность')
  })
  it('keeps the learner’s own words', () => {
    locale.set('ru')
    expect(topicTitle(null, 'Why is the sky blue')).toBe('Why is the sky blue')
    expect(knownTitle('Why is the sky blue')).toBe('Why is the sky blue')
  })
})
