import { beforeEach, describe, expect, it, vi } from 'vitest'
import type { PlacesPort } from '../bridge/places'
import type { WebPort } from '../bridge/webstore'
import { data } from './app.svelte'
import { freshData } from './core.fixture'
import { places } from './places.svelte'
import { pinTopic, renameTopic } from './topics'

const refusal = { code: 'internal', message: 'disk full', retryable: true }

describe('changes of the lists are on screen at the press', () => {
  let port: WebPort
  let store: PlacesPort
  const id = 'own-1'
  const row = () => data.threadSummary(id) as ReturnType<typeof data.threadSummary> & { folder_id?: string | null }

  beforeEach(async () => {
    ;({ port } = await freshData())
    const held = port as WebPort & { places?: PlacesPort }
    store = held.places ?? (port as unknown as PlacesPort)
    await places.refresh(store)
    await data.createOwn(id, 'First name')
  })

  it('takes a deleted topic off the list at once and brings it back when the store refuses', async () => {
    vi.spyOn(port, 'threadArchive').mockRejectedValueOnce(refusal)
    const done = places.remove(id)
    await Promise.resolve()
    expect(row()?.archived).toBe(true)
    expect(await done).toBeNull()
    expect(row()?.archived).toBe(false)
    expect(places.groups.flatMap((g) => g.topics.map((th) => th.id))).toContain(id)
  })

  it('keeps what is still being stored when a sync reads the list', async () => {
    const all = { threads: [], notes: [], settings: false, all: true }
    const topic = data.createOwnNow('own-2', 'Just asked')
    const pin = pinTopic(id, true)
    vi.spyOn(port, 'threadList').mockResolvedValueOnce([{ ...row(), pinned: false } as never])
    await data.pulled(all)
    expect(data.threadSummary('own-2')?.title).toBe('Just asked')
    expect(data.details['own-2']).toBeDefined()
    expect(row()?.pinned).toBe(true)
    await Promise.all([topic, pin])
  })

  it('pins at once and unpins again when the store refuses', async () => {
    vi.spyOn(port, 'threadPin').mockRejectedValueOnce(refusal)
    const done = pinTopic(id, true)
    expect(row()?.pinned).toBe(true)
    expect(await done).toBe(false)
    expect(row()?.pinned).toBe(false)
  })

  it('renames at once, keeps the order of two names and rolls a refused one back', async () => {
    const first = renameTopic(id, 'Second name')
    expect(row()?.title).toBe('Second name')
    vi.spyOn(port, 'threadRename').mockImplementationOnce(port.threadRename.bind(port)).mockRejectedValueOnce(refusal)
    const second = renameTopic(id, 'Third name')
    expect(row()?.title).toBe('Third name')
    await Promise.all([first, second])
    expect(row()?.title).toBe((await port.threadOpen({ thread_id: id })).thread.title)
  })

  it('moves at once and puts a refused topic back exactly as it stood', async () => {
    const before = { ...row() }
    vi.spyOn(store, 'threadPlace').mockRejectedValueOnce(refusal)
    const done = places.move(id, 'physics', null)
    expect(row()?.subject).toBe('physics')
    expect(await done).toBe(false)
    expect(row()).toEqual(before)
    expect(Object.hasOwn(row()!, 'folder_id')).toBe(Object.hasOwn(before, 'folder_id'))
  })

  it('shows a changed folder at once, with its topics, and rolls a refusal back', async () => {
    const folder = (await places.save({ name: 'Old', subject: 'physics', test_date: null }))!
    await places.move(id, 'physics', folder.id)
    vi.spyOn(store, 'folderSave').mockRejectedValueOnce(refusal)
    const changed = await places.save({ id: folder.id, name: 'New', subject: 'history', test_date: null })
    expect(changed?.name).toBe('New')
    expect([places.folders[0].name, row()?.subject]).toEqual(['New', 'history'])
    await vi.waitFor(() => expect([places.folders[0].name, row()?.subject]).toEqual(['Old', 'physics']))
  })
})
