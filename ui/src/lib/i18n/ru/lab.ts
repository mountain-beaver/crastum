// Lab screen.
import type english from '../en/lab'
import type { Russian } from '../types'

export default {
  'lab.title': 'Модели',
  'lab.tabs': 'Модели',
  'lab.tab.sine': 'Синус',
  'lab.tab.parabola': 'Парабола',
  'lab.tab.slope': 'Наклон',
  'lab.tab.harmonic': 'Колебания',
  'lab.tab.ohm': 'Закон Ома',
  'lab.tab.binary-search': 'Двоичный поиск',
  'lab.tab.powers-of-two': 'Степени двойки',
  'lab.tab.solids': '3D-тела',
  'lab.openTopic': 'Открыть тему',

  // Solids: model and controls
  'lab.solid.label': 'Тело',
  'lab.solid.cylinder': 'Цилиндр',
  'lab.solid.cone': 'Конус',
  'lab.reset': 'Сбросить',
  'lab.reset.done': 'Модель вернулась к начальным значениям.',
  'lab.stage.role': '3D-модель',
  'lab.stage.label': 'Вращаемая 3D-модель: {solid}',
  'lab.stage.hint': 'Вращайте мышью, пальцем или клавишами со стрелками',
  'lab.stage.summary':
    'Радиус {radius} см, высота {height} см. Сечение на уровне {slice} % высоты, радиус сечения {sliceRadius} см.',
  'lab.stage.radius': 'r = {value} см',
  'lab.radius': 'Радиус',
  'lab.height': 'Высота',
  'lab.slice': 'Высота сечения',
  'lab.value.cm': '{value} см',
  'lab.value.percent': '{value} %',

  // Solids: result strip and data table
  'lab.result.label': 'Результат',
  'lab.result.volume': 'Объём',
  'lab.result.area': 'Площадь сечения',
  'lab.result.cm3': '{value} см³',
  'lab.result.cm2': '{value} см²',
  'lab.result.announce':
    '{solid}. Объём в кубических сантиметрах: {volume}. Площадь сечения в квадратных сантиметрах: {area}. Сечение на уровне {slice} % высоты, радиус сечения в сантиметрах: {sliceRadius}.',
  'lab.table.open': 'Открыть таблицу данных',
  'lab.table.button': 'Таблица',
  'lab.table.title': 'Таблица данных',
  'lab.table.caption': '{solid} · радиус {radius} см · высота {height} см · объём {volume} см³',
  'lab.table.slice': 'Сечение, %',
  'lab.table.height': 'Высота, см',
  'lab.table.radius': 'Радиус, см',
  'lab.table.area': 'Площадь, см²',
  'lab.table.current': '{slice} · сейчас',

  // Solids: prediction
  'lab.predict.heading': 'Проверьте свой прогноз',
  'lab.predict.choices': 'Ваш прогноз',
  'lab.predict.correct':
    'Верно. При r = {radius} см и h = {height} см объём цилиндра {cylinder} см³, а объём конуса {cone} см³.',
  'lab.predict.stale': 'Числа изменились. Чтобы сравнить, выберите ответ заново.',
  'lab.predict.loading': 'Загрузка вопроса',
  'lab.predict.missing': 'В наборе лаборатории этого вопроса нет.',
  'lab.predict.checking': 'Проверяем ваш ответ',
  'lab.thread': 'Лаборатория тел',
  'lab.predict.wrong':
    'Не совсем. Сравните объёмы: при r = {radius} см и h = {height} см объём цилиндра {cylinder} см³, а объём конуса {cone} см³.',
} satisfies Russian<typeof english>
