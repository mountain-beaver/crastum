// Words on the model. Functions take numbers already written in the language on screen.
import type { PerLanguage } from '../types'
import { de } from './words.de'
import { es } from './words.es'
import { ptBR } from './words.pt-BR'

export interface Words {
  curve: string
  map: string
  loss: string
  knob: string
  knobAt: (w: string) => string
  slope: (s: string) => string
  size: string
  step: string
  run: string
  again: string
  stepButton: string
  steps: string
  gone: string
  start: string
  deepest: string
  otherValley: string
  gradient: string
  spotAt: (a: string, b: string) => string
  /** What a screen reader hears after a change. */
  said: (s: { w: string; slope: string; steps: number }) => string
  saidGone: (steps: number) => string
  saidMap: (s: { a: string; b: string; steps: number }) => string
  fog: string
}

const ruSteps = (n: number) => (n % 10 === 1 && n % 100 !== 11 ? 'шаг' : [2, 3, 4].includes(n % 10) && ![12, 13, 14].includes(n % 100) ? 'шага' : 'шагов')

export const words = {
  en: {
    curve: 'The loss for every position of the knob. Drag the ball or use the arrow keys.',
    map: 'The loss for two knobs, seen from above. Drag the point or use the arrow keys.',
    loss: 'loss',
    knob: 'Knob w',
    knobAt: (w) => `w = ${w}`,
    slope: (s) => `slope ${s}`,
    size: 'Step size η',
    step: 'step',
    run: 'Let go',
    again: 'Start over',
    stepButton: 'Take a step',
    steps: 'Steps',
    gone: 'gone',
    start: 'start',
    deepest: 'the lowest place',
    otherValley: 'only the nearest one',
    gradient: 'gradient',
    spotAt: (a, b) => `a = ${a}, b = ${b}`,
    said: ({ w, slope, steps }) => `${steps ? `After ${steps} ${steps === 1 ? 'step' : 'steps'}: ` : ''}w = ${w}, slope ${slope}.`,
    saidGone: (steps) => `After ${steps} steps the ball has left the picture. The loss keeps growing.`,
    saidMap: ({ a, b, steps }) => `${steps ? `After ${steps} steps: ` : ''}a = ${a}, b = ${b}.`,
    fog: 'Fog. Only the ground around the ball is visible. To the right it goes down.',
  },
  ru: {
    curve: 'Ошибка при каждом положении ручки. Перетащи шарик или двигай его стрелками.',
    map: 'Ошибка для двух ручек, вид сверху. Перетащи точку или двигай её стрелками.',
    loss: 'ошибка',
    knob: 'Ручка w',
    knobAt: (w) => `w = ${w}`,
    slope: (s) => `наклон ${s}`,
    size: 'Размер шага η',
    step: 'шаг',
    run: 'Отпустить',
    again: 'Сначала',
    stepButton: 'Сделать шаг',
    steps: 'Шагов',
    gone: 'улетел',
    start: 'старт',
    deepest: 'самое низкое место',
    otherValley: 'только ближайшая низина',
    gradient: 'градиент',
    spotAt: (a, b) => `a = ${a}, b = ${b}`,
    said: ({ w, slope, steps }) => `${steps ? `После ${steps === 1 ? 'одного шага' : `${steps} шагов`}: ` : ''}w = ${w}, наклон ${slope}.`,
    saidGone: (steps) => `${steps} ${ruSteps(steps)}, и шарик улетел с картинки. Ошибка продолжает расти.`,
    saidMap: ({ a, b, steps }) => `${steps ? `Шагов: ${steps}. ` : ''}a = ${a}, b = ${b}.`,
    fog: 'Туман. Видно только землю рядом с шариком. Вправо она уходит вниз.',
  },
  de,
  es,
  'pt-BR': ptBR,
} satisfies PerLanguage<Words>
