// Words on the model. Functions take numbers already written in the language on screen.
import type { PerLanguage } from '../types'
import type { Choice, Knob, Slot } from './math'

export interface Words {
  net: string
  chain: string
  values: string
  slopes: string
  loss: (v: string) => string
  nudged: (knob: string, loss: string) => string
  slopeAbout: (v: string) => string
  runs: (n: number) => string
  askNudge: string
  askStrongest: string
  nudgeButton: (knob: string) => string
  pickButton: (knob: string) => string
  notStrongest: string
  names: Readonly<Record<Knob, string>>
  slot: Readonly<Record<Slot, string>>
  slopeBy: (name: string) => string
  factor: Readonly<Record<Choice['name'], string>>
  askFactor: (slot: string) => string
  why: Readonly<Record<Slot, string>>
  allOpen: string
  again: string
  compare: string
  compared: (w1: string, b: string, w2: string) => string
  w3: string
  w1: string
  rate: string
  roads: (dy: string, w2: string, w3: string) => string
  noLoss: string
  closedGate: string
  openGate: string
  atStart: (v: string) => string
  each: (r: string) => string
  start: string
  end: string
  cost: (nudges: number) => string
  back: string
  saidStart: string
  saidNudge: (s: { knob: string; slope: string }) => string
  saidSlope: (s: { name: string; value: string }) => string
  saidFork: (s: { dh: string; loss: string }) => string
  saidClosed: (s: { a: string; loss: string; w1: string }) => string
  saidRate: (s: { r: string; v: string }) => string
}

const ruRuns = (n: number) => (n % 10 === 1 && n % 100 !== 11 ? 'прогон' : [2, 3, 4].includes(n % 10) && ![12, 13, 14].includes(n % 100) ? 'прогона' : 'прогонов')

export const words = {
  en: {
    net: 'A tiny network: the values on the way forward and the slopes of the loss on the way back.',
    chain: 'Ten links in a row and the slope that reaches each of them from the end.',
    values: 'values',
    slopes: 'slopes',
    loss: (v) => `loss L = ${v}`,
    nudged: (knob, loss) => `${knob} + 0.001: L = ${loss}`,
    slopeAbout: (v) => `slope ≈ ${v}`,
    runs: (n) => `extra runs: ${n}`,
    askNudge: 'Nudge a knob by 0.001',
    askStrongest: 'Which knob changes the loss most?',
    nudgeButton: (knob) => `Nudge ${knob}`,
    pickButton: (knob) => `${knob} changes it most`,
    notStrongest: 'Compare the sizes, ignoring the signs.',
    names: { w1: 'w₁', b: 'b', w2: 'w₂' },
    slot: { y: 'y', w2: 'w₂', h: 'h', a: 'a', w1: 'w₁', b: 'b' },
    slopeBy: (name) => `slope by ${name}`,
    factor: { end: '2·(y − 4)', square: '(y − 4)²', h: 'h', w2: 'w₂', one: '1', a: 'a', x: 'x', w1: 'w₁', b: 'b' },
    askFactor: (slot) => (slot === 'y' ? 'Slope by y: which is it?' : `Slope by ${slot}: multiply by what?`),
    why: {
      y: 'That is the loss itself. A slope says how fast the square changes.',
      w2: 'Move w₂ a little: y = w₂·h changes h times as much.',
      h: 'Move h a little: y = w₂·h changes w₂ times as much.',
      a: 'The bend is open: h grows exactly as much as a.',
      w1: 'Move w₁ a little: a = w₁·x + b changes x times as much.',
      b: 'Move b a little: a = w₁·x + b changes by the same amount.',
    },
    allOpen: 'All slopes found in one pass.',
    again: 'Once more',
    compare: 'Check by nudging',
    compared: (w1, b, w2) => `By nudging: w₁ ${w1}, b ${b}, w₂ ${w2}. One run for each.`,
    w3: 'Weight w₃',
    w1: 'Weight w₁',
    rate: 'Local slope r',
    roads: (dy, w2, w3) => `by h = ${dy}·${w2} + ${dy}·${w3}`,
    noLoss: 'The loss is 0, so every slope is 0.',
    closedGate: 'The bend is closed: its slope is 0.',
    openGate: 'The bend is open: its slope is 1.',
    atStart: (v) => `slope at the start: ${v}`,
    each: (r) => `each link ×${r}`,
    start: 'start',
    end: 'end',
    cost: (nudges) => `By nudging: ${nudges} extra runs. Backwards: 1 pass.`,
    back: 'The slopes go from right to left.',
    saidStart: 'The slopes are found from the end to the start in one pass.',
    saidNudge: ({ knob, slope }) => `Knob ${knob} nudged: its slope is about ${slope}.`,
    saidSlope: ({ name, value }) => `Slope by ${name} is ${value}.`,
    saidFork: ({ dh, loss }) => `Slope by h is ${dh}, the loss is ${loss}.`,
    saidClosed: ({ a, loss, w1 }) => `a = ${a}, the loss is ${loss}, the slope by w₁ is ${w1}.`,
    saidRate: ({ r, v }) => `Local slope ${r}: ten links back the slope is ${v}.`,
  },
  ru: {
    net: 'Крошечная сеть: значения по дороге вперёд и наклоны ошибки по дороге назад.',
    chain: 'Десять звеньев подряд и наклон, который доходит с конца до каждого из них.',
    values: 'значения',
    slopes: 'наклоны',
    loss: (v) => `ошибка L = ${v}`,
    nudged: (knob, loss) => `${knob} + 0,001: L = ${loss}`,
    slopeAbout: (v) => `наклон ≈ ${v}`,
    runs: (n) => `лишних прогонов: ${n}`,
    askNudge: 'Сдвинь ручку на 0,001',
    askStrongest: 'Какая ручка сильнее всех меняет ошибку?',
    nudgeButton: (knob) => `Сдвинуть ${knob}`,
    pickButton: (knob) => `Сильнее всех ${knob}`,
    notStrongest: 'Сравни величины, не глядя на знак.',
    names: { w1: 'w₁', b: 'b', w2: 'w₂' },
    slot: { y: 'y', w2: 'w₂', h: 'h', a: 'a', w1: 'w₁', b: 'b' },
    slopeBy: (name) => `наклон по ${name}`,
    factor: { end: '2·(y − 4)', square: '(y − 4)²', h: 'h', w2: 'w₂', one: '1', a: 'a', x: 'x', w1: 'w₁', b: 'b' },
    askFactor: (slot) => (slot === 'y' ? 'Наклон по y: что из двух?' : `Наклон по ${slot}: на что умножить?`),
    why: {
      y: 'Это сама ошибка. А наклон говорит, как быстро меняется квадрат.',
      w2: 'Сдвинь w₂: y = w₂·h изменится в h раз сильнее.',
      h: 'Сдвинь h: y = w₂·h изменится в w₂ раз сильнее.',
      a: 'Заслонка открыта: h растёт ровно так же, как a.',
      w1: 'Сдвинь w₁: a = w₁·x + b изменится в x раз сильнее.',
      b: 'Сдвинь b: a = w₁·x + b изменится ровно на столько же.',
    },
    allOpen: 'Все наклоны найдены за один проход.',
    again: 'Ещё раз',
    compare: 'Проверить сдвигом',
    compared: (w1, b, w2) => `Сдвигами: w₁ ${w1}, b ${b}, w₂ ${w2}. По прогону на каждую.`,
    w3: 'Вес w₃',
    w1: 'Вес w₁',
    rate: 'Местный наклон r',
    roads: (dy, w2, w3) => `по h = ${dy}·${w2} + ${dy}·${w3}`,
    noLoss: 'Ошибка равна 0, и все наклоны тоже.',
    closedGate: 'Заслонка закрыта: её наклон равен 0.',
    openGate: 'Заслонка открыта: её наклон равен 1.',
    atStart: (v) => `наклон в начале: ${v}`,
    each: (r) => `каждое звено ×${r}`,
    start: 'начало',
    end: 'конец',
    cost: (nudges) => `Сдвигами: ${nudges} лишних ${ruRuns(nudges)}. Назад: 1 проход.`,
    back: 'Наклоны идут справа налево.',
    saidStart: 'Наклоны находятся от конца к началу за один проход.',
    saidNudge: ({ knob, slope }) => `Ручка ${knob} сдвинута: её наклон примерно ${slope}.`,
    saidSlope: ({ name, value }) => `Наклон по ${name} равен ${value}.`,
    saidFork: ({ dh, loss }) => `Наклон по h равен ${dh}, ошибка ${loss}.`,
    saidClosed: ({ a, loss, w1 }) => `a = ${a}, ошибка ${loss}, наклон по w₁ равен ${w1}.`,
    saidRate: ({ r, v }) => `Местный наклон ${r}: через десять звеньев наклон ${v}.`,
  },
} satisfies PerLanguage<Words>
