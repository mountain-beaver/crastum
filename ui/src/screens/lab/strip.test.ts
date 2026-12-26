import { describe, expect, it } from 'vitest'
import { AREA_TABS } from '../../lib/router/routes'
import { MODEL_ICONS, centredScroll, hiddenEdges, stepTab } from './strip'

describe('model strip', () => {
  it('has its own icon for every model', () => {
    const icons = AREA_TABS.lab.map((id) => MODEL_ICONS[id])
    expect(new Set(icons).size).toBe(AREA_TABS.lab.length)
  })

  it('arrows wrap, Home and End jump, other keys are left alone', () => {
    expect(stepTab('ArrowRight', 0, 8)).toBe(1)
    expect(stepTab('ArrowRight', 7, 8)).toBe(0)
    expect(stepTab('ArrowLeft', 0, 8)).toBe(7)
    expect(stepTab('Home', 5, 8)).toBe(0)
    expect(stepTab('End', 2, 8)).toBe(7)
    expect(stepTab('Tab', 2, 8)).toBeNull()
  })

  it('tells which ends hide more', () => {
    expect(hiddenEdges(0, 800, 800)).toEqual({ start: false, end: false })
    expect(hiddenEdges(0, 360, 700)).toEqual({ start: false, end: true })
    expect(hiddenEdges(100, 360, 700)).toEqual({ start: true, end: true })
    expect(hiddenEdges(339.5, 360, 700)).toEqual({ start: true, end: false })
  })

  it('centres the chosen item as far as the scroller reaches', () => {
    expect(centredScroll(0, 90, 360, 700)).toBe(0)
    expect(centredScroll(300, 90, 360, 700)).toBe(165)
    expect(centredScroll(610, 90, 360, 700)).toBe(340)
    expect(centredScroll(100, 90, 800, 800)).toBe(0)
  })
})
