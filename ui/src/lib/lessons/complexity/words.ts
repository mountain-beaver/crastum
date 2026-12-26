// Words on the model. Functions take numbers already written in the language on screen.
import type { PerLanguage } from '../types'

export interface Words {
  startLabel: string
  rowLabel: string
  pairsLabel: string
  halveLabel: string
  fadeLabel: string
  sortLabel: string
  names: (n: number) => string
  second: string
  looks: string
  comparisons: string
  questions: string
  moves: string
  sought: string
  length: string
  place: string
  placeText: (at: number, n: number) => string
  worst: (n: number) => string
  withNames: (n: number, value: string) => string
  longest: (n: number) => string
  shortest: (n: number) => string
  halved: (half: number) => string
  listSize: string
  chores: string
  every: string
  round: (r: number, k: number) => string
  nextRound: string
  again: string
  twice: string
  half: string
  saidStart: (grown: boolean) => string
  saidRow: (s: { n: number; at: number }) => string
  saidPairs: (s: { n: number; steps: number }) => string
  saidHalve: (s: { n: number; steps: number }) => string
  saidFade: (s: { n: string; chores: string; every: string }) => string
  saidSort: (s: { n: number; round: number; rounds: number; moves: number }) => string
}

const ru = (n: number, one: string, few: string, many: string) =>
  n % 10 === 1 && n % 100 !== 11 ? one : n % 10 >= 2 && n % 10 <= 4 && (n % 100 < 12 || n % 100 > 14) ? few : many

export const words = {
  en: {
    startLabel: 'The work of comparing each name with each name, drawn as a square.',
    rowLabel: 'A row of names in no order. Move the sought name, or drag the end of the row to change its length.',
    pairsLabel: 'One cell for every pair of names. Drag the corner of the square to change the number of names.',
    halveLabel: 'A sorted list and what is left of it after each question. Drag the end of the top row.',
    fadeLabel: 'The steps of two programs as areas: a strip of width 100 and a square.',
    sortLabel: 'Merge sort, one row for every round.',
    names: (n) => `${n.toLocaleString('en-GB')} names`,
    second: '1 s',
    looks: 'looks',
    comparisons: 'comparisons',
    questions: 'questions',
    moves: 'moves',
    sought: 'looked for',
    length: 'Length of the list',
    place: 'Place of the sought name',
    placeText: (at, n) => `place ${at} of ${n}`,
    worst: (n) => `worst case: ${n}`,
    withNames: (n, value) => `${n} names: ${value}`,
    longest: (n) => `max ${n}`,
    shortest: (n) => `min ${n}`,
    halved: (half) => `dashed line: half, ${half.toLocaleString('en-GB')}`,
    listSize: 'Names in the list n',
    chores: '100n steps',
    every: 'n² steps',
    round: (r, k) => `round ${r} of ${k}`,
    nextRound: 'Next round',
    again: 'Mix again',
    twice: 'Twice as long',
    half: 'Half as long',
    saidStart: (grown) => (grown ? 'The square of 2000 names holds four squares of 1000 names, 1 second each.' : 'A square for 1000 names: 1 second.'),
    saidRow: ({ n, at }) => `${n} names. The sought name is at place ${at}, so it takes ${at} ${at === 1 ? 'look' : 'looks'}.`,
    saidPairs: ({ n, steps }) => `${n} names, ${steps} ${steps === 1 ? 'comparison' : 'comparisons'}.`,
    saidHalve: ({ n, steps }) => `${n} names, ${steps} ${steps === 1 ? 'question' : 'questions'} to get down to one.`,
    saidFade: ({ n, chores, every }) => `${n} names. The first program takes ${chores} steps, the second ${every}.`,
    saidSort: ({ n, round, rounds, moves }) => `${n} names, round ${round} of ${rounds}, ${moves} moves.`,
  },
  ru: {
    startLabel: 'Работа по сравнению каждого имени с каждым, нарисованная квадратом.',
    rowLabel: 'Ряд имён без порядка. Двигай искомое имя или тяни за конец ряда, чтобы менять его длину.',
    pairsLabel: 'По клетке на каждую пару имён. Тяни за угол квадрата, чтобы менять число имён.',
    halveLabel: 'Упорядоченный список и то, что остаётся от него после каждого вопроса. Тяни за конец верхнего ряда.',
    fadeLabel: 'Шаги двух программ в виде площадей: полоса шириной 100 и квадрат.',
    sortLabel: 'Сортировка слиянием, по ряду на каждый проход.',
    names: (n) => `${n.toLocaleString('ru-RU')} ${ru(n, 'имя', 'имени', 'имён')}`,
    second: '1 с',
    looks: 'просмотров',
    comparisons: 'сравнений',
    questions: 'вопросов',
    moves: 'перекладываний',
    sought: 'ищем это',
    length: 'Длина списка',
    place: 'Место искомого имени',
    placeText: (at, n) => `место ${at} из ${n}`,
    worst: (n) => `худший случай: ${n}`,
    withNames: (n, value) => `${n} ${ru(n, 'имя', 'имени', 'имён')}: ${value}`,
    longest: (n) => `макс. ${n}`,
    shortest: (n) => `мин. ${n}`,
    halved: (half) => `пунктир: половина, ${half.toLocaleString('ru-RU')}`,
    listSize: 'Имён в списке n',
    chores: '100n шагов',
    every: 'n² шагов',
    round: (r, k) => `проход ${r} из ${k}`,
    nextRound: 'Ещё проход',
    again: 'Перемешать',
    twice: 'Вдвое длиннее',
    half: 'Вдвое короче',
    saidStart: (grown) => (grown ? 'В квадрате для 2000 имён помещаются четыре квадрата для 1000 имён, по секунде каждый.' : 'Квадрат для 1000 имён: 1 секунда.'),
    saidRow: ({ n, at }) => `Имён: ${n}. Искомое стоит на месте ${at}, просмотров нужно ${at}.`,
    saidPairs: ({ n, steps }) => `Имён: ${n}, сравнений: ${steps}.`,
    saidHalve: ({ n, steps }) => `Имён: ${n}. Вопросов, пока не останется одно: ${steps}.`,
    saidFade: ({ n, chores, every }) => `Имён: ${n}. Первой программе нужно шагов: ${chores}, второй: ${every}.`,
    saidSort: ({ n, round, rounds, moves }) => `Имён: ${n}, проход ${round} из ${rounds}, перекладываний: ${moves}.`,
  },
} satisfies PerLanguage<Words>
