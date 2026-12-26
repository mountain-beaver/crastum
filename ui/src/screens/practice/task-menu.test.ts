// TaskMenu: icon button rendering, withdrawal call, undo toast, failure handling and single-flight guard.
import { render } from 'svelte/server'
import { afterEach, describe, expect, it, vi } from 'vitest'
import type { PlacesPort } from '../../lib/bridge/places'
import { places } from '../../lib/data/places.svelte'
import { toast } from '../../lib/ui/toast.svelte'
import TaskMenu from './TaskMenu.svelte'
import { createWithdraw } from './review.svelte'

afterEach(() => {
  places.port = null
  if (toast.status) toast.dismiss(toast.status.id)
  if (toast.alert) toast.dismiss(toast.alert.id)
})

function mockPort(overrides: Partial<PlacesPort> = {}): PlacesPort {
  return {
    taskWithdraw: vi.fn().mockResolvedValue(undefined),
    taskRestore: vi.fn().mockResolvedValue(undefined),
    ...overrides,
  } as unknown as PlacesPort
}

describe('TaskMenu', () => {
  it('renders the quiet menu trigger button', () => {
    const out = render(TaskMenu, {
      props: { pack_id: 'atlas.slope', task_id: 't1', onwithdrawn: () => {} },
    }).body
    expect(out).toContain('data-testid="task-menu"')
    expect(out).toContain('More about this task')
  })

  it('withdraws with reason, shows undo toast that restores, and calls onwithdrawn', async () => {
    const port = mockPort()
    places.port = port
    const onwithdrawn = vi.fn()
    const run = createWithdraw(() => ({ pack_id: 'atlas.slope', task_id: 't1' }), onwithdrawn)

    expect(await run('unclear')).toBe(true)
    expect(port.taskWithdraw).toHaveBeenCalledWith({ pack_id: 'atlas.slope', task_id: 't1', reason: 'unclear' })
    expect(onwithdrawn).toHaveBeenCalledOnce()
    expect(toast.status?.text).toBe('Taken out of the review')
    expect(toast.status?.action?.label).toBe('Put back')

    toast.status!.action!.run()
    await Promise.resolve()
    expect(port.taskRestore).toHaveBeenCalledWith({ pack_id: 'atlas.slope', task_id: 't1' })
  })

  it('shows restoreFailed alert when taskRestore fails', async () => {
    const port = mockPort({ taskRestore: vi.fn().mockRejectedValue(new Error('boom')) })
    places.port = port
    const run = createWithdraw(() => ({ pack_id: 'atlas.slope', task_id: 't1' }), () => {})

    await run('answer')
    toast.status!.action!.run()
    await vi.waitFor(() => expect(toast.alert?.text).toBe('The task could not be put back'))
  })

  it('shows withdrawFailed alert and leaves state untouched on failure', async () => {
    const port = mockPort({ taskWithdraw: vi.fn().mockRejectedValue(new Error('down')) })
    places.port = port
    const onwithdrawn = vi.fn()
    const run = createWithdraw(() => ({ pack_id: 'atlas.slope', task_id: 't1' }), onwithdrawn)

    expect(await run('off_topic')).toBe(false)
    expect(onwithdrawn).not.toHaveBeenCalled()
    expect(toast.alert?.text).toBe('The task could not be taken out')
    expect(toast.status).toBeNull()
  })

  it('coalesces a double click into a single taskWithdraw call', async () => {
    let release!: () => void
    const held = new Promise<void>((r) => (release = r))
    const port = mockPort({ taskWithdraw: vi.fn().mockImplementation(() => held) })
    places.port = port
    const onwithdrawn = vi.fn()
    const run = createWithdraw(() => ({ pack_id: 'atlas.slope', task_id: 't1' }), onwithdrawn)

    const p1 = run('answer')
    const p2 = run('answer')
    release()
    const [r1, r2] = await Promise.all([p1, p2])
    expect([r1, r2]).toEqual([true, false])
    expect(port.taskWithdraw).toHaveBeenCalledTimes(1)
    expect(onwithdrawn).toHaveBeenCalledTimes(1)
  })
})
