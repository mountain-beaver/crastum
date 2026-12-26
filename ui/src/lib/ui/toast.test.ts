import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { MIN_REST_MS, STATUS_MS, toast } from './toast.svelte'

describe('status toast timer', () => {
  beforeEach(() => vi.useFakeTimers())
  afterEach(() => {
    if (toast.status) toast.dismiss(toast.status.id)
    vi.useRealTimers()
  })

  it('leaves after STATUS_MS when nobody touches it', () => {
    const id = toast.show('Saved')
    vi.advanceTimersByTime(STATUS_MS - 1)
    expect(toast.status?.id).toBe(id)
    vi.advanceTimersByTime(1)
    expect(toast.status).toBeNull()
  })

  it('waits while focused or hovered and resumes with the time it had left', () => {
    const id = toast.show('Plan updated')
    vi.advanceTimersByTime(1000)
    toast.hold(id, 'focus')
    vi.advanceTimersByTime(STATUS_MS * 4)
    expect(toast.status?.id).toBe(id)
    toast.hold(id, 'hover')
    toast.release(id, 'focus')
    vi.advanceTimersByTime(STATUS_MS * 4)
    expect(toast.status?.id, 'hover still holds it').toBe(id)
    toast.release(id, 'hover')
    vi.advanceTimersByTime(STATUS_MS - 1000 - 1)
    expect(toast.status?.id).toBe(id)
    vi.advanceTimersByTime(1)
    expect(toast.status).toBeNull()
  })

  it('stays at least MIN_REST_MS after a late release', () => {
    const id = toast.show('Plan updated')
    vi.advanceTimersByTime(STATUS_MS - 100)
    toast.hold(id, 'hover')
    toast.release(id, 'hover')
    vi.advanceTimersByTime(MIN_REST_MS - 1)
    expect(toast.status?.id).toBe(id)
    vi.advanceTimersByTime(1)
    expect(toast.status).toBeNull()
  })

  it('a new toast starts unheld and a stale release does not restart it', () => {
    const first = toast.show('One')
    toast.hold(first, 'focus')
    const second = toast.show('Two')
    toast.release(first, 'focus')
    vi.advanceTimersByTime(STATUS_MS)
    expect(toast.status).toBeNull()
    expect(second).toBeGreaterThan(first)
  })
})

describe('a notice that the data is not being saved', () => {
  it('stays through later alerts until it is dismissed', () => {
    vi.useFakeTimers()
    const id = toast.show('Saved by a newer Crastum', { keep: true })
    toast.show('Something else failed', { tone: 'alert' })
    expect(toast.show('Saved by a newer Crastum', { tone: 'alert' })).toBe(id)
    vi.advanceTimersByTime(60_000)
    expect(toast.kept?.text).toBe('Saved by a newer Crastum')
    toast.dismiss(id)
    expect(toast.kept).toBeNull()
    vi.useRealTimers()
  })
})
