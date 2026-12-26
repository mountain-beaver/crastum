// Words on the model. Functions take numbers already written in the language on screen.
import type { PerLanguage } from '../types'

export interface Words {
  records: string
  record: (n: number) => string
  heads: string
  tails: string
  longest: (n: number) => string
  fromCoin: string
  invented: string
  chart: string
  shareAfter: (n: string, count: number) => string
  noThrows: string
  throwsAxis: string
  throwN: (n: string) => string
  throwGroup: string
  lastThrows: string
  up: string
  side: string
  myLine: (p: string) => string
  estimate: string
  check: string
  notYet: (n: string) => string
  offLine: string
  onLine: string
  capped: string
  bar: string
  headShare: string
  tosses: string
  ahead: string
  half: string
  unpaired: (n: string) => string
  headCount: (n: string) => string
  tailCount: (n: string) => string
  dice: string
  firstDie: string
  secondDie: string
  marked: string
  cell: (a: number, b: number) => string
  clear: string
  square: string
  eventA: (p: string) => string
  eventB: (p: string) => string
  overlap: (p: string) => string
  bothLabel: string
  corner: string
  cornerAt: (a: string, b: string, both: string) => string
  tries: string
  onceLabel: string
  rollsLabel: string
  noSix: string
  withSix: string
  fewest: string
  tooFew: string
  tooMany: string
  isFewest: string
  saidRecords: (revealed: boolean) => string
  saidShare: (n: string, count: number, share: string) => string
  saidBar: (tosses: string, lead: string, share: string) => string
  saidGrid: (marked: number) => string
  saidSquare: (a: string, b: string, both: string) => string
  saidTries: (rolls: string, p: string) => string
}

const ruThrows = (n: number) => (n % 10 === 1 && n % 100 !== 11 ? 'броска' : 'бросков')

export const words = {
  en: {
    records: 'Two records of 40 coin tosses. A filled circle is heads, an empty one is tails.',
    record: (n) => `Record ${n}`,
    heads: 'heads',
    tails: 'tails',
    longest: (n) => `longest run: ${n}`,
    fromCoin: 'from the coin',
    invented: 'made up',
    chart: 'Share of throws with the point up, throw after throw. Drag the dashed line to your estimate.',
    shareAfter: (n, count) => `Point up after ${n} ${count === 1 ? 'throw' : 'throws'}`,
    noThrows: 'No throws yet',
    throwsAxis: 'throws',
    throwN: (n) => `+${n}`,
    throwGroup: 'Throw the tack',
    lastThrows: 'last',
    up: 'up',
    side: 'side',
    myLine: (p) => `my estimate ${p}`,
    estimate: 'Your estimate of the share',
    check: 'Check my line',
    notYet: (n) => `The line can be checked after ${n} throws.`,
    offLine: 'Not there yet. Look where the curve runs now.',
    onLine: 'The line is where the share holds.',
    capped: 'That is as many throws as the model makes.',
    bar: 'All tosses as one bar: pairs of heads and tails at the sides, heads without a pair in the middle.',
    headShare: 'Share of heads',
    tosses: 'Tosses',
    ahead: 'Heads ahead by',
    half: 'half',
    unpaired: (n) => `heads without a pair: ${n}`,
    headCount: (n) => `heads ${n}`,
    tailCount: (n) => `tails ${n}`,
    dice: 'The 36 pairs of two dice. Mark pairs with Enter or a click; arrows move between them.',
    firstDie: 'first die',
    secondDie: 'second die',
    marked: 'Marked pairs',
    cell: (a, b) => `first die ${a}, second die ${b}`,
    clear: 'Clear',
    square: 'A square of all tries. Its width is event A, its height is event B, the overlap is both.',
    eventA: (p) => `A: ${p}`,
    eventB: (p) => `B: ${p}`,
    overlap: (p) => `both ${p}`,
    bothLabel: 'A and B',
    corner: 'Corner of the overlap',
    cornerAt: (a, b, both) => `A ${a}, B ${b}, both ${both}`,
    tries: 'Each row is one more roll: the filled part has at least one six, the rest has none.',
    onceLabel: 'At least one six',
    rollsLabel: 'Rolls',
    noSix: 'no six',
    withSix: 'at least one six',
    fewest: 'That is the fewest',
    tooFew: 'Still not more likely than not.',
    tooMany: 'Yes, but fewer rolls would do.',
    isFewest: 'Yes: one roll fewer is too few.',
    saidRecords: (revealed) => (revealed ? 'Record 2 came from the coin and has six alike in a row. Record 1 was made up.' : 'Two records of 40 tosses.'),
    saidShare: (n, count, share) => `${n} ${count === 1 ? 'throw' : 'throws'}, share with the point up ${share}.`,
    saidBar: (tosses, lead, share) => `${tosses} tosses, heads ahead by ${lead}, share of heads ${share}.`,
    saidGrid: (marked) => `${marked} of 36 pairs marked.`,
    saidSquare: (a, b, both) => `Event A ${a}, event B ${b}, both ${both}.`,
    saidTries: (rolls, p) => `Rolls: ${rolls}. At least one six: ${p}.`,
  },
  ru: {
    records: 'Две записи по 40 бросков монеты. Закрашенный кружок означает орла, пустой означает решку.',
    record: (n) => `Запись ${n}`,
    heads: 'орёл',
    tails: 'решка',
    longest: (n) => `самая длинная серия: ${n}`,
    fromCoin: 'это монета',
    invented: 'придумана',
    chart: 'Доля бросков остриём вверх от броска к броску. Перетащи пунктир туда, где, по-твоему, она держится.',
    shareAfter: (n, count) => `Остриём вверх после ${n} ${ruThrows(count)}`,
    noThrows: 'Бросков ещё не было',
    throwsAxis: 'броски',
    throwN: (n) => `+${n}`,
    throwGroup: 'Бросить кнопку',
    lastThrows: 'последние',
    up: 'вверх',
    side: 'на боку',
    myLine: (p) => `моя оценка ${p}`,
    estimate: 'Твоя оценка доли',
    check: 'Проверить черту',
    notYet: (n) => `Черту можно проверить после ${n} бросков.`,
    offLine: 'Пока не там. Посмотри, где сейчас идёт кривая.',
    onLine: 'Черта там, где держится доля.',
    capped: 'Больше модель не бросает.',
    bar: 'Все броски одной полосой: пары из орла и решки по краям, орлы без пары в середине.',
    headShare: 'Доля орлов',
    tosses: 'Бросков',
    ahead: 'Орлов больше на',
    half: 'половина',
    unpaired: (n) => `орлов без пары: ${n}`,
    headCount: (n) => `орлов ${n}`,
    tailCount: (n) => `решек ${n}`,
    dice: '36 пар на двух кубиках. Пару отмечают клавишей Enter или щелчком, стрелки переходят между парами.',
    firstDie: 'первый кубик',
    secondDie: 'второй кубик',
    marked: 'Отмечено пар',
    cell: (a, b) => `первый кубик ${a}, второй ${b}`,
    clear: 'Снять всё',
    square: 'Квадрат всех опытов. Ширина показывает событие A, высота событие B, пересечение оба сразу.',
    eventA: (p) => `A: ${p}`,
    eventB: (p) => `B: ${p}`,
    overlap: (p) => `оба ${p}`,
    bothLabel: 'A и B',
    corner: 'Угол пересечения',
    cornerAt: (a, b, both) => `A ${a}, B ${b}, оба ${both}`,
    tries: 'Каждая строка добавляет ещё один бросок: в закрашенной части есть хоть одна шестёрка, в остальной ни одной.',
    onceLabel: 'Хоть одна шестёрка',
    rollsLabel: 'Бросков',
    noSix: 'ни одной',
    withSix: 'есть шестёрка',
    fewest: 'Меньше нельзя',
    tooFew: 'Шестёрка пока менее вероятна.',
    tooMany: 'Да, но хватит и меньше бросков.',
    isFewest: 'Да, на бросок меньше уже мало.',
    saidRecords: (revealed) => (revealed ? 'Вторая запись получена от монеты, в ней шесть одинаковых подряд. Первая придумана.' : 'Две записи по 40 бросков.'),
    saidShare: (n, _count, share) => `Бросков: ${n}. Доля остриём вверх ${share}.`,
    saidBar: (tosses, lead, share) => `Бросков ${tosses}, орлов больше на ${lead}, доля орлов ${share}.`,
    saidGrid: (marked) => `Отмечено пар: ${marked} из 36.`,
    saidSquare: (a, b, both) => `Событие A ${a}, событие B ${b}, оба ${both}.`,
    saidTries: (rolls, p) => `Бросков: ${rolls}. Хоть одна шестёрка: ${p}.`,
  },
} satisfies PerLanguage<Words>
