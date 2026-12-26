// Words on the model. Functions take numbers already written in the language on screen.
import type { PerLanguage } from '../types'
import { de } from './words.de'
import { es } from './words.es'
import { ptBR } from './words.pt-BR'

export interface Words {
  train: string
  wave: string
  corner: string
  seconds: string
  metres: string
  /** Units after a number. */
  s: string
  m: string
  speed: string
  slope: string
  perSecond: string
  yourLine: string
  secondPoint: string
  tangent: string
  yourGuess: string
  zoom: string
  times: (n: string) => string
  height: string
  slopeCurve: string
  point: string
  left: string
  right: string
  saidLine: (slope: string) => string
  saidSecant: (h: string, rise: string, slope: string) => string
  saidZoom: (times: string) => string
  saidTrace: (x: string, slope: string) => string
  saidCorner: (side: 'left' | 'right', slope: string) => string
}

export const words = {
  en: {
    train: 'Distance covered by the train over time: a curve that gets steeper.',
    wave: 'Above: a curve with a hill and a hollow. Below: its slope, drawn as the point moves.',
    corner: 'Two straight lines that meet in a corner at zero.',
    seconds: 'time, s',
    metres: 'distance, m',
    s: 's',
    m: 'm',
    speed: 'Your line',
    slope: 'Slope',
    perSecond: 'm/s',
    yourLine: 'Line through the point at second 2',
    secondPoint: 'Second point',
    tangent: 'tangent',
    yourGuess: 'your guess',
    zoom: 'Magnifier',
    times: (n) => `× ${n}`,
    height: 'f(x)',
    slopeCurve: 'slope f′(x)',
    point: 'Point on the curve',
    left: 'on the left −1',
    right: 'on the right 1',
    saidLine: (slope) => `The line has slope ${slope} metres per second.`,
    saidSecant: (h, rise, slope) => `The second point is ${h} s later and ${rise} m farther. Slope ${slope}.`,
    saidZoom: (times) => `Magnified ${times} times.`,
    saidTrace: (x, slope) => `x = ${x}, slope ${slope}.`,
    saidCorner: (side, slope) => `The second point is on the ${side}. Slope ${slope}.`,
  },
  ru: {
    train: 'Путь поезда по времени: кривая, которая становится всё круче.',
    wave: 'Сверху кривая с холмом и ямой. Снизу её наклон, он рисуется, пока движется точка.',
    corner: 'Две прямые, которые сходятся углом в нуле.',
    seconds: 'время, с',
    metres: 'путь, м',
    s: 'с',
    m: 'м',
    speed: 'Твоя линия',
    slope: 'Наклон',
    perSecond: 'м/с',
    yourLine: 'Линия через точку на второй секунде',
    secondPoint: 'Вторая точка',
    tangent: 'касательная',
    yourGuess: 'твоя догадка',
    zoom: 'Лупа',
    times: (n) => `× ${n}`,
    height: 'f(x)',
    slopeCurve: 'наклон f′(x)',
    point: 'Точка на кривой',
    left: 'слева −1',
    right: 'справа 1',
    saidLine: (slope) => `Наклон линии ${slope} метра в секунду.`,
    saidSecant: (h, rise, slope) => `Вторая точка позже на ${h} с и дальше на ${rise} м. Наклон ${slope}.`,
    saidZoom: (times) => `Увеличено в ${times} раз.`,
    saidTrace: (x, slope) => `x = ${x}, наклон ${slope}.`,
    saidCorner: (side, slope) => `Вторая точка ${side === 'left' ? 'слева' : 'справа'}. Наклон ${slope}.`,
  },
  de,
  es,
  'pt-BR': ptBR,
} satisfies PerLanguage<Words>
