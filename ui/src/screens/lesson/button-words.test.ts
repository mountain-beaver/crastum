import { describe, expect, it } from 'vitest'
import { t } from '../../lib/i18n'
import { byButton, fromButton } from './button-words'

describe('words of a button', () => {
  it('knows the suggestions, also after a restart', () => {
    expect(fromButton(t('lesson.chat.simpler'))).toBe(true)
    expect(fromButton(` ${t('lesson.chat.justExplain')} `)).toBe(true)
  })
  it('remembers what a scene sent, and leaves typed words alone', () => {
    expect(fromButton('Explain sin 40°')).toBe(false)
    expect(byButton('Explain sin 40°')).toBe('Explain sin 40°')
    expect(fromButton('Explain sin 40°')).toBe(true)
    expect(fromButton('Почему парабола симметрична?')).toBe(false)
  })
})
