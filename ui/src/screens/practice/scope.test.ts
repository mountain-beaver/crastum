import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import type { PlacesPort } from '../../lib/bridge/places'
import { freshData, solveTopic } from '../../lib/data/core.fixture'
import { places } from '../../lib/data/places.svelte'
import { review } from './review.svelte'

const maths = { kind: 'subject', subject: 'mathematics' } as const
const base = new Date(2026, 11, 16, 9).getTime()

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] })
  vi.setSystemTime(base)
  review.reset()
})

afterEach(() => {
  places.port = null
  review.reset()
  vi.useRealTimers()
})

it('keeps the plain queue request on a port without places', async () => {
  const { port } = await freshData()
  const read = vi.spyOn(port, 'reviewQueue')
  await review.select(maths, true)
  expect(read).toHaveBeenCalledWith({ day_start_utc: expect.any(Number) })
  expect(review.scope).toBeUndefined()
  expect(review.ahead).toBe(false)
})

it('keeps a preparation scoped across reads, then goes back to the full queue', async () => {
  const { port } = await freshData()
  places.port = { folderList: async () => [], skillList: async () => [] } as unknown as PlacesPort
  await solveTopic(port, 'slope', 1)
  // The next day: answered today, a skill is not offered again; later it is simply due.
  vi.setSystemTime(base + 24 * 3600000)
  const read = vi.spyOn(port, 'reviewQueue')
  await review.select(maths, true)
  expect(review.current).toBeTruthy()
  await review.load()
  expect(read).toHaveBeenLastCalledWith({ scope: maths, ahead: true, day_start_utc: expect.any(Number) })
  await review.select()
  expect(read).toHaveBeenLastCalledWith({ day_start_utc: expect.any(Number) })
  expect(review.scope).toBeUndefined()
})

it('goes back to everything when the folder of the scope is gone', async () => {
  const { port } = await freshData()
  places.port = { folderList: async () => [], skillList: async () => [] } as unknown as PlacesPort
  await solveTopic(port, 'slope', 1)
  vi.setSystemTime(base + 73 * 3600000)
  await review.select({ kind: 'folder', folder_id: 'exam' }, true)
  expect(review.scope).toBeUndefined()
  expect(review.ahead).toBe(false)
  expect(review.loadError).toBeNull()
  expect(review.current).toBeTruthy()
})

it('prepares with what is due first, so a full day of due cards is never an empty list', async () => {
  const { port } = await freshData()
  places.port = { folderList: async () => [], skillList: async () => [] } as unknown as PlacesPort
  await solveTopic(port, 'slope', 1)
  vi.setSystemTime(base + 73 * 3600000)
  await review.select(maths, true)
  expect(review.current).toBeTruthy()
  expect(review.current?.reason).not.toBe('ahead')
  expect(review.ahead).toBe(false)
})
