import { afterAll, describe, expect, it } from 'vitest'
import type { ContentPort } from '../bridge/port'
import { locale } from '../i18n'
import { data, DEFAULT_PREFS } from './app.svelte'

/** A port whose answers are held until `answer()`, so the test sees what is asked together. */
function held(over: Record<string, unknown> = {}) {
  const asked: string[] = []
  const waiting: (() => void)[] = []
  const answers: Record<string, unknown> = {
    packList: [],
    threadList: [{ id: 't-sine', kind: 'lesson', topic: 'sine' }],
    noteList: [],
    preferencesGet: DEFAULT_PREFS,
    planGet: { revisions: [], active: null },
    runsOpen: [],
    threadOpen: { thread: { id: 't-sine', topic: 'sine' }, runs: [{ run_id: 'a', finished: true }, { run_id: 'b', finished: true }] },
    runFinish: { finished_utc: 1 },
    ...over,
  }
  const port = new Proxy({ host: 'native' } as Record<string, unknown>, {
    get: (own, name: string) =>
      name in answers
        ? () => new Promise((done, refuse) => {
            asked.push(name)
            const a = answers[name]
            waiting.push(() => (a instanceof Error ? refuse(a) : done(a)))
          })
        : own[name],
  }) as unknown as ContentPort
  const tick = () => new Promise((r) => setTimeout(r))
  const answer = async () => {
    waiting.splice(0).forEach((w) => w())
    await tick()
  }
  return { port, asked, tick, answer }
}

async function started(over?: Record<string, unknown>) {
  const h = held(over)
  const done = data.restart(h.port)
  for (let i = 0; i < 4; i++) {
    await h.tick()
    await h.answer()
  }
  await done
  return h
}

describe('reading at start', () => {
  afterAll(() => locale.set('auto'))

  it('asks together for what does not depend on each other', async () => {
    const h = held()
    const done = data.restart(h.port)
    await h.tick()
    expect(h.asked).toEqual(['packList', 'threadList', 'noteList', 'preferencesGet', 'planGet', 'runsOpen'])
    await h.answer()
    expect(h.asked.slice(6)).toEqual(['threadOpen'])
    await h.answer()
    expect(h.asked.slice(7)).toEqual(['runFinish', 'runFinish'])
    await h.answer()
    await done
    expect(data.results.map((r) => r.run.run_id)).toEqual(['a', 'b'])
    expect(data.failure).toBeNull()
  })

  it('reads the packs again only for another language', async () => {
    locale.set('en')
    const h = await started()
    const packLists = () => h.asked.filter((n) => n === 'packList').length
    await data.refreshPacks()
    expect(packLists()).toBe(1)
    locale.set('ru')
    const again = data.refreshPacks()
    await h.answer()
    await again
    expect(packLists()).toBe(2)
  })

  it('asks once more for packs that were refused at start', async () => {
    const h = await started({ packList: new Error('busy') })
    expect([data.status, data.failure]).toEqual(['ready', null])
    void data.refreshPacks()
    await h.tick()
    expect(h.asked.filter((n) => n === 'packList')).toHaveLength(2)
  })
})
