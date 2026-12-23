import { describe, expect, it } from 'vitest'
import { router } from './router.svelte'

describe('the way out of Settings', () => {
  it('goes back to the place Settings was opened from', () => {
    router.go('plan', 'map')
    router.go('settings', 'data')
    router.closeSettings()
    expect(router.path).toBe('plan/map')
  })

  it('keeps that place through Skills and Library, which are pages under Settings', () => {
    router.go('plan', 'map')
    router.go('settings', 'advanced')
    router.go('skills')
    router.go('settings', 'advanced')
    router.go('library')
    router.go('settings')
    router.closeSettings()
    expect(router.path).toBe('plan/map')
  })

  it('goes to the start screen when Settings was the first place', () => {
    router.go('start')
    router.go('skills')
    router.go('settings')
    router.closeSettings()
    expect(router.path).toBe('start')
  })
})
