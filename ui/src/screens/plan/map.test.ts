// The knowledge map store on the real core: the pack choices (plan topics, the lab), the map of
// the chosen pack with the learner's evidence, and a late reply that must not win.
import { beforeEach, describe, expect, it } from 'vitest'
import type { WebPort } from '../../lib/bridge/webstore'
import { freshData, solveTopic } from '../../lib/data/core.fixture'
import { LESSON_IDS } from '../../lib/lessons/registry'
import { mapStore } from './map.svelte'

let port: WebPort
beforeEach(async () => {
  ;({ port } = await freshData())
  mapStore.pack = null
  mapStore.map = null
  mapStore.lab = null
})

describe('knowledge map store', () => {
  it('offers the plan topics first and the lab, and maps the chosen pack', async () => {
    await solveTopic(port, 'slope', 1)
    await mapStore.load()
    const ids = mapStore.choices.map((c) => c.pack_id)
    expect(ids).toContain('atlas.solids')
    expect(new Set(ids).size).toBe(ids.length)
    mapStore.pack = 'atlas.slope'
    await mapStore.load()
    const m = mapStore.map!
    expect(m.pack).toBe('atlas.slope')
    expect(m.nodes.find((n) => n.id === 'rise-over-run')!.category).toBe('first_try')
    expect(m.nodes.filter((n) => n.category === 'not_yet' || n.category === 'unknown').length).toBe(m.nodes.length - 1)
  })

  it('offers every ready lesson and maps it from its own pack', async () => {
    await mapStore.load()
    const lessons = mapStore.choices.filter((c) => c.lesson).map((c) => c.lesson)
    expect(lessons).toEqual(LESSON_IDS)
    mapStore.pack = 'atlas.derivative'
    await mapStore.load()
    expect(mapStore.map!.pack).toBe('atlas.derivative')
    expect(mapStore.map!.nodes.every((n) => n.category === 'unknown' || n.category === 'not_yet')).toBe(true)
  })

  it('keeps the map of the last choice when replies come back out of order', async () => {
    await mapStore.load()
    mapStore.pack = 'atlas.slope'
    const first = mapStore.load()
    mapStore.pack = 'atlas.solids'
    const second = mapStore.load()
    await Promise.all([first, second])
    expect(mapStore.map!.pack).toBe('atlas.solids')
  })
})
