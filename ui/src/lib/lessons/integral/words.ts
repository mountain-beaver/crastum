// Words on the model. Functions take numbers already written in the language on screen.
import type { PerLanguage } from '../types'

export interface Words {
  race: string
  strips: string
  walk: string
  running: string
  anti: string
  time: string
  speed: string
  anna: string
  boris: string
  start: string
  m: (n: string) => string
  /** A moment on the clock. */
  s: (n: string) => string
  differ: (gap: string) => string
  stripsDial: string
  width: (dt: string) => string
  together: (gap: string) => string
  fromStart: string
  walkedAll: (m: string) => string
  rightEdge: string
  areaSoFar: string
  areaFrom: string
  constant: string
  saidRace: (guessed: boolean) => string
  saidStrips: (n: string, lower: string, upper: string) => string
  saidWalk: (t: string, place: string, walked: string) => string
  saidRunning: (t: string, v: string, area: string) => string
  saidAnti: (t: string, upper: string, lower: string) => string
}

export const words = {
  en: {
    race: 'The speeds of two runners over ten seconds, and the two runners on a track.',
    strips: 'A rising speed over time, cut into strips. The area of the strips is the distance.',
    walk: 'A speed that falls from above zero to below it, the area up to a chosen moment, and the place reached.',
    running: 'Above: the speed and the area up to a moment. Below: that area as a function of the moment.',
    anti: 'Above: the height 3t² and the area from 1. Below: a function whose slope is that height.',
    time: 'time, s',
    speed: 'speed, m/s',
    anna: 'Anna',
    boris: 'Boris',
    start: 'start',
    m: (n) => `${n} m`,
    s: (n) => `${n} s`,
    differ: (gap) => `The sums differ by ${gap} m`,
    stripsDial: 'number of strips',
    width: (dt) => `Δt = ${dt} s`,
    together: (gap) => `together ${gap} m`,
    fromStart: 'From the start',
    walkedAll: (m) => `walked ${m} m`,
    rightEdge: 'Right edge of the time',
    areaSoFar: 'Area so far',
    areaFrom: 'Area from 1',
    constant: 'added to t³',
    saidRace: (guessed) => (guessed ? 'Anna covered 40 metres, Boris 35. Anna gained 9 metres before second 6 and Boris won 4 back after it.' : 'Anna runs at 4 metres per second. Boris speeds up from 1 to 6 metres per second.'),
    saidStrips: (n, lower, upper) => `${n} strips. The distance is between ${lower} and ${upper} metres.`,
    saidWalk: (t, place, walked) => `Second ${t}: ${place} metres from the start, ${walked} metres walked.`,
    saidRunning: (t, v, area) => `Second ${t}: speed ${v}, area so far ${area}.`,
    saidAnti: (t, upper, lower) => `Right edge ${t}. F there is ${upper}, at 1 it is ${lower}.`,
  },
  ru: {
    race: 'Скорости двух бегунов за десять секунд и сами бегуны на дорожке.',
    strips: 'Растущая скорость по времени, нарезанная на полоски. Площадь полосок равна пути.',
    walk: 'Скорость, которая падает и уходит ниже нуля, площадь до выбранного мгновения и место, где ты оказался.',
    running: 'Сверху скорость и площадь до выбранного мгновения. Снизу эта площадь как функция мгновения.',
    anti: 'Сверху высота 3t² и площадь от 1. Снизу функция, наклон которой равен этой высоте.',
    time: 'время, с',
    speed: 'скорость, м/с',
    anna: 'Аня',
    boris: 'Борис',
    start: 'старт',
    m: (n) => `${n} м`,
    s: (n) => `${n} с`,
    differ: (gap) => `Суммы расходятся на ${gap} м`,
    stripsDial: 'сколько полосок',
    width: (dt) => `Δt = ${dt} с`,
    together: (gap) => `вместе ${gap} м`,
    fromStart: 'От старта',
    walkedAll: (m) => `пройдено ${m} м`,
    rightEdge: 'Правый край времени',
    areaSoFar: 'Накоплено',
    areaFrom: 'Площадь от 1',
    constant: 'прибавлено к t³',
    saidRace: (guessed) => (guessed ? 'Аня пробежала 40 метров, Борис 35. До шестой секунды Аня ушла вперёд на 9 метров, потом Борис отыграл 4.' : 'Аня бежит 4 метра в секунду. Борис разгоняется от 1 до 6 метров в секунду.'),
    saidStrips: (n, lower, upper) => `Полосок ${n}. Путь между ${lower} и ${upper} м.`,
    saidWalk: (t, place, walked) => `Секунда ${t}: от старта ${place} м, пройдено ${walked} м.`,
    saidRunning: (t, v, area) => `Секунда ${t}: скорость ${v}, площадь до этого мига ${area}.`,
    saidAnti: (t, upper, lower) => `Правый край ${t}. Там F равна ${upper}, при 1 она равна ${lower}.`,
  },
} satisfies PerLanguage<Words>
