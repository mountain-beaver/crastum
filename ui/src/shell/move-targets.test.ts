import { describe, expect, it, vi } from 'vitest'
import { SUBJECTS } from '../lib/bridge/places'
import { moveTargets } from './move-targets'

describe('move to', () => {
  it('offers every subject but the one the topic is loose in', () => {
    const ids = moveTargets(() => {}, { subject: 'physics', folder_id: null }).map((x) => x.id)
    expect(ids).toHaveLength(SUBJECTS.length - 1)
    expect(ids).not.toContain('move-physics')
  })
  it('keeps the subject of a topic that sits in a folder, and moves without a folder', () => {
    const move = vi.fn()
    const targets = moveTargets(move, { subject: 'physics', folder_id: 'dir-a' })
    targets.find((x) => x.id === 'move-physics')!.run()
    expect(move).toHaveBeenCalledWith('physics', null)
  })
})
