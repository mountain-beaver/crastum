import { afterEach, describe, expect, it } from 'vitest'
import { content } from '../bridge/content'
import { locale } from '../i18n'

afterEach(() => locale.set('en'))

describe('the words of a scene', () => {
  it('has no English left in Russian, in any built-in scene', () => {
    locale.set('ru')
    for (const topic of content.topics()) {
      const { param, output, axisNames } = content.lesson(topic.id).scene
      const text = [param.name, param.unit, output.unit, axisNames.x, axisNames.y].join(' ')
      // Symbols are one letter, or sin: a word of two letters or more would be English.
      expect(text.replaceAll('sin', ''), topic.id).not.toMatch(/[a-z]{2}/i)
    }
    expect(content.lesson('sine').scene.param.name).toBe('Угол в градусах')
  })

  it('keeps the English of the scene as it was', () => {
    expect(content.lesson('sine').scene.param.name).toBe('Angle in degrees')
    expect(content.lesson('ohm').scene.param.unit).toBe(' V')
  })
})
