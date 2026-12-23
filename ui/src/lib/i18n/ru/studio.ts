import type english from '../en/studio'
import type { Russian } from '../types'

export default {
  // Picks (suggested replies, sent as the learner's words)
  'lesson.studio.pick.here': 'А здесь?',

  // The wheel
  'lesson.studio.stage.wheel': 'Колесо',
  'lesson.studio.stage.circle': 'Единичная окружность',
  'lesson.studio.stage.reading': 'sin {angle}°',
  'lesson.studio.stage.cos': 'cos {angle}° {rel} {value}',
  'lesson.studio.stage.radius': 'Радиус = 1',
  'lesson.studio.stage.label': 'Угол в градусах: {angle}, высота {value}. Перетащите точку или используйте ползунок.',
  'lesson.studio.stage.expand': 'Развернуть лабораторию',
  'lesson.studio.stage.lab': 'Лаборатория синуса',
  'lesson.studio.stage.collapse': 'Закрыть лабораторию',
  'lesson.studio.stage.pause': 'Пауза',
  'lesson.studio.stage.playPair': 'Показать сравнение',
  'lesson.studio.stage.playTurn': 'Показать оборот',
  'lesson.studio.stage.rewind': 'Вернуться в начало',
  'lesson.studio.stage.slider': 'Угол в градусах',
  'lesson.studio.stage.number': 'Задать угол',
  'lesson.studio.stage.explain': 'Объяснить {angle}° в чате',
} satisfies Russian<typeof english>
