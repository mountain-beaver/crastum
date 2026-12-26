// Words on the model. Functions take numbers already written in the language on screen.
import type { PerLanguage } from '../types'

export interface Words {
  plot: string
  ageAxis: string
  heightAxis: string
  sum: string
  leftHand: string
  rightHand: string
  slopeDial: string
  interceptDial: string
  perYear: (k: string) => string
  cm: (h: string) => string
  rise: (k: string) => string
  atZero: (b: string) => string
  target: (h: string) => string
  bestSlope: string
  middleChild: string
  oldestChild: string
  putBack: string
  age: string
  years: (age: number) => string
  lineSays: (h: string) => string
  really: (h: string) => string
  missAt: string
  saidSum: (sum: string) => string
  saidKnobs: (k: string, b: string) => string
  saidBest: (k: string) => string
  saidAge: (age: string, line: string, real: string) => string
}

const ruPlural = (n: number, one: string, few: string, many: string) =>
  n % 10 === 1 && n % 100 !== 11 ? one : [2, 3, 4].includes(n % 10) && ![12, 13, 14].includes(n % 100) ? few : many

const enYears = (n: number) => `${n} ${n === 1 ? 'year' : 'years'}`
const ruYears = (n: number) => `${n} ${ruPlural(n, 'год', 'года', 'лет')}`

export const words = {
  en: {
    plot: 'Heights of nine children by age, and a straight line through them.',
    ageAxis: 'age, years',
    heightAxis: 'height, cm',
    sum: 'Sum of squared misses',
    leftHand: 'Left end of the line',
    rightHand: 'Right end of the line',
    slopeDial: 'Slope k',
    interceptDial: 'Intercept b',
    perYear: (k) => `${k} cm a year`,
    cm: (h) => `${h} cm`,
    rise: (k) => `+${k} cm`,
    atZero: (b) => `b = ${b} cm`,
    target: (h) => `wanted ${h}`,
    bestSlope: 'The best line grows',
    middleChild: 'Height of the child aged 7',
    oldestChild: 'Height of the child aged 11',
    putBack: 'Put the heights back',
    age: 'Age asked about',
    years: enYears,
    lineSays: (h) => `line: ${h} cm`,
    really: (h) => `really: ${h}`,
    missAt: 'The line is off by',
    saidSum: (sum) => `Sum of squared misses: ${sum}.`,
    saidKnobs: (k, b) => `The line grows ${k} cm a year and says ${b} cm at age 0.`,
    saidBest: (k) => `The best line grows ${k} cm a year.`,
    saidAge: (age, line, real) => `At age ${age} the line says ${line} cm, really about ${real} cm.`,
  },
  ru: {
    plot: 'Рост девяти детей разного возраста и прямая по этим точкам.',
    ageAxis: 'возраст, лет',
    heightAxis: 'рост, см',
    sum: 'Сумма квадратов промахов',
    leftHand: 'Левый край прямой',
    rightHand: 'Правый край прямой',
    slopeDial: 'Наклон k',
    interceptDial: 'Сдвиг b',
    perYear: (k) => `${k} см в год`,
    cm: (h) => `${h} см`,
    rise: (k) => `+${k} см`,
    atZero: (b) => `b = ${b} см`,
    target: (h) => `нужно ${h}`,
    bestSlope: 'Лучшая прямая растёт на',
    middleChild: 'Рост ребёнка 7 лет',
    oldestChild: 'Рост ребёнка 11 лет',
    putBack: 'Вернуть прежние',
    age: 'Про какой возраст спрашиваем',
    years: ruYears,
    lineSays: (h) => `прямая: ${h} см`,
    really: (h) => `на деле: ${h}`,
    missAt: 'Прямая ошибается на',
    saidSum: (sum) => `Сумма квадратов промахов: ${sum}.`,
    saidKnobs: (k, b) => `Прямая растёт на ${k} см в год и в возрасте 0 называет ${b} см.`,
    saidBest: (k) => `Лучшая прямая растёт на ${k} см в год.`,
    saidAge: (age, line, real) => `Возраст ${age}: прямая называет ${line} см, на деле около ${real} см.`,
  },
} satisfies PerLanguage<Words>
