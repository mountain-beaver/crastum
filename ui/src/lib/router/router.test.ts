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

  it('leaves the page behind the window as it was', () => {
    router.go('plan', 'map')
    const token = router.focusToken
    router.go('settings', 'data')
    expect([router.area, router.tab, router.settings, router.path, router.page]).toEqual(['plan', 'map', 'data', 'settings/data', 'plan/map'])
    router.setSection('privacy')
    router.setSection('nothing')
    expect(router.settings).toBe('privacy')
    router.closeSettings()
    expect([router.settings, router.path, router.focusToken]).toEqual([null, 'plan/map', token])
  })

  it('closes when another page is opened, also the one behind it', () => {
    router.go('plan', 'map')
    router.go('settings')
    router.go('plan', 'route')
    expect([router.settings, router.path]).toEqual([null, 'plan/route'])
    router.go('settings')
    router.newSession()
    expect([router.settings, router.path]).toEqual([null, 'start'])
  })

  it('goes to the start screen when Settings was the first place', () => {
    router.go('start')
    router.go('skills')
    router.go('settings')
    router.closeSettings()
    expect(router.path).toBe('start')
  })
})
