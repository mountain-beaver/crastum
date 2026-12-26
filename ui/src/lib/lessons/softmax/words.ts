// Words on the model. Functions take numbers already written in the language on screen.
import type { PerLanguage } from '../types'

export interface Words {
  picture: string
  /** The sentence without its last word; the words that may end it, four of them. */
  sentence: string
  next: readonly [string, string, string, string]
  score: string
  share: string
  scoreOf: (word: string) => string
  whole: string
  percent: (n: string) => string
  /** The first share against the second. */
  ratio: (value: string) => string
  added: (n: string) => string
  outline: string
  raise: string
  lower: string
  edge: string
  temperature: string
  /** Beside the two buttons there is no room for the letter. */
  heat: string
  draw: string
  top: string
  times: (n: number) => string
  saidScores: (list: string) => string
  saidRatio: (value: string) => string
  saidDrawn: (list: string) => string
  one: (word: string, score: string, share: string) => string
  came: (word: string, n: number) => string
}

const ruTimes = (n: number) => ([2, 3, 4].includes(n % 10) && ![12, 13, 14].includes(n % 100) ? 'раза' : 'раз')

export const words = {
  en: {
    picture: 'Four words that may come next, their scores and their shares.',
    sentence: 'The cat jumped onto the',
    next: ['sofa', 'table', 'fence', 'piano'],
    score: 'score',
    share: 'share',
    scoreOf: (word) => `Score of “${word}”`,
    whole: 'all shares together: 100%',
    percent: (n) => `${n}%`,
    ratio: (v) => `sofa : table = ${v}`,
    added: (n) => `+${n} to every score`,
    outline: 'dashed: scores 3, 2, 1, 0 at T = 1',
    raise: 'All +1',
    lower: 'All −1',
    edge: 'end of the scale',
    temperature: 'Temperature T',
    heat: 'Temperature',
    draw: 'Draw ×100',
    top: 'Top ×100',
    times: (n) => `${n} ${n === 1 ? 'time' : 'times'}`,
    saidScores: (list) => `${list}.`,
    saidRatio: (v) => `The share of the sofa is ${v} times the share of the table.`,
    saidDrawn: (list) => `Out of 100: ${list}.`,
    one: (word, score, share) => `${word}: score ${score}, share ${share}`,
    came: (word, n) => `${word} ${n}`,
  },
  ru: {
    picture: 'Четыре слова, которыми может продолжиться фраза, их баллы и доли.',
    sentence: 'Кот запрыгнул на',
    next: ['диван', 'стол', 'забор', 'рояль'],
    score: 'балл',
    share: 'доля',
    scoreOf: (word) => `Балл слова «${word}»`,
    whole: 'все доли вместе: 100%',
    percent: (n) => `${n}%`,
    ratio: (v) => `диван : стол = ${v}`,
    added: (n) => `+${n} к каждому баллу`,
    outline: 'пунктир: баллы 3, 2, 1, 0 при T = 1',
    raise: 'Всем +1',
    lower: 'Всем −1',
    edge: 'край шкалы',
    temperature: 'Температура T',
    heat: 'Температура',
    draw: 'Наугад ×100',
    top: 'Лидер ×100',
    times: (n) => `${n} ${ruTimes(n)}`,
    saidScores: (list) => `${list}.`,
    saidRatio: (v) => `Отношение доли дивана к доле стола: ${v}.`,
    saidDrawn: (list) => `Из 100: ${list}.`,
    one: (word, score, share) => `${word}: балл ${score}, доля ${share}`,
    came: (word, n) => `${word} ${n}`,
  },
} satisfies PerLanguage<Words>
