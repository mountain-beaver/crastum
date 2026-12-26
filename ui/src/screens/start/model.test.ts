// Ready lessons in "resume": their thread is found, named in the language on screen and opened as
// the lesson's page.
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import { data } from '../../lib/data/app.svelte'
import { freshData } from '../../lib/data/core.fixture'
import { locale } from '../../lib/i18n'
import { router } from '../../lib/router/router.svelte'
import { lastThread, resumeOf } from './model'

beforeEach(async () => {
  await freshData()
  router.go('start')
})
afterEach(() => locale.set('en'))

describe('resume with a ready lesson', () => {
  it('offers nothing for a lesson that was never started', () => {
    expect(lastThread()).toBeUndefined()
  })

  it('leads back to the lesson page', async () => {
    await data.topicThread('derivative', 'The derivative as slope', 'mathematics')
    expect(lastThread()?.id).toBe('t-derivative')
    locale.set('ru')
    const resume = resumeOf('t-derivative')!
    expect(resume.title).toBe('Производная как наклон')
    resume.open()
    expect([router.area, router.tab]).toEqual(['course', 'derivative'])
  })
})
