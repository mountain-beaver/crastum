// @vitest-environment jsdom
import type { Component } from 'svelte'
import { describe, expect, it, vi } from 'vitest'
import { areaOfControl, ScreenStore, type Loaders } from './screen-store.svelte'

const Screen = (() => ({})) as unknown as Component
const module = async () => ({ default: Screen })

describe('screens read as files', () => {
  it('reads one file once, however many ask', async () => {
    const load = vi.fn(module)
    const store = new ScreenStore({ plan: load })
    expect(store.settled('plan')).toBe(false)
    await Promise.all([store.ahead('plan'), store.load('plan'), store.load('plan')])
    expect(load).toHaveBeenCalledTimes(1)
    expect(store.of('plan')).toBe(Screen)
  })

  it('shows a refusal of the screen asked for, not of one read ahead', async () => {
    const load = vi.fn<NonNullable<Loaders['lab']>>(() => Promise.reject(new Error('gone')))
    const store = new ScreenStore({ lab: load })
    await store.ahead('lab')
    expect(store.failed('lab')).toBe(false)
    await store.load('lab')
    expect([store.failed('lab'), store.settled('lab')]).toEqual([true, true])
    load.mockImplementation(module)
    await store.load('lab')
    expect([store.failed('lab'), store.of('lab')]).toEqual([false, Screen])
  })

  it('retries with a new page where it can, else asks for the file again', async () => {
    const load = vi.fn(module)
    const store = new ScreenStore({ lab: load })
    const reload = vi.fn()
    await store.retry('lab', { canReload: async () => true, reload })
    expect([reload.mock.calls.length, load.mock.calls.length]).toEqual([1, 0])
    await store.retry('lab', { canReload: async () => false, reload })
    expect([reload.mock.calls.length, load.mock.calls.length]).toEqual([1, 1])
  })

  it('reads every screen ahead, and stops when told', async () => {
    vi.useFakeTimers()
    const load = vi.fn(module)
    new ScreenStore({ plan: load, lab: load }).readAhead()
    await vi.runAllTimersAsync()
    expect(load).toHaveBeenCalledTimes(2)
    new ScreenStore({ plan: load }).readAhead()()
    await vi.runAllTimersAsync()
    expect(load).toHaveBeenCalledTimes(2)
    vi.useRealTimers()
  })

  it('knows where a control of the sidebar leads', () => {
    document.body.innerHTML = '<button data-testid="nav-map"><span></span></button><button data-testid="theme-toggle"></button>'
    expect(areaOfControl(document.querySelector('span'))).toBe('plan')
    expect(areaOfControl(document.querySelector('[data-testid=theme-toggle]'))).toBeUndefined()
    expect(areaOfControl(window)).toBeUndefined()
  })
})
