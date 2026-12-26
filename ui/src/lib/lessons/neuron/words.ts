// Words on the model. Functions take numbers already written in the language on screen.
import type { PerLanguage } from '../types'

export interface Words {
  plane: string
  point: string
  pointAt: (x: string, y: string) => string
  lineA: string
  lineB: string
  lineAt: (letter: string, t: string) => string
  wantYes: string
  wantNo: string
  right: (n: number, of: number) => string
  out: (o: number) => string
  zeros: (n: number, of: number) => string
  zeroLine: string
  w1: string
  w2: string
  bias: string
  wA: string
  wB: string
  asOne: string
  notOne: string
  bend: string
  seen: string
  /** What a screen reader hears after a change. */
  saidStart: (s: { right: number }) => string
  saidSum: (s: { x: string; y: string; s: string; out: number }) => string
  saidTurn: (s: { right: number; of: number }) => string
  saidBend: (s: { w1: string; w2: string; b: string }) => string
  saidBent: string
  saidThree: (s: { a: string; b: string; right: number; of: number }) => string
}

export const words = {
  en: {
    plane: 'A plane of two inputs, x₁ to the right and x₂ up.',
    point: 'The pair of inputs. Arrow keys move it.',
    pointAt: (x, y) => `x₁ = ${x}, x₂ = ${y}`,
    lineA: 'Line of neuron A',
    lineB: 'Line of neuron B',
    lineAt: (letter, t) => `${letter}: x₁ + x₂ = ${t}`,
    wantYes: 'needs 1',
    wantNo: 'needs 0',
    right: (n, of) => `right: ${n} of ${of}`,
    out: (o) => `answer ${o}`,
    zeros: (n, of) => `zeros found: ${n} of ${of}`,
    zeroLine: 'sum 0',
    w1: 'Weight w₁',
    w2: 'Weight w₂',
    bias: 'Bias b',
    wA: 'Weight of A',
    wB: 'Weight of B',
    asOne: 'Still one neuron',
    notOne: 'No longer one neuron',
    bend: 'Bend after A and B',
    seen: 'What C sees',
    saidStart: ({ right }) => `The line has ${right} of the 4 points on the right side.`,
    saidSum: ({ x, y, s, out }) => `Inputs ${x} and ${y}: the sum is ${s}, the answer ${out}.`,
    saidTurn: ({ right, of }) => `${right} of ${of} points get the answer they need.`,
    saidBend: ({ w1, w2, b }) => `Without the bend the network is one neuron with weights ${w1} and ${w2} and bias ${b}.`,
    saidBent: 'With the bend the border of the network is made of pieces of two lines.',
    saidThree: ({ a, b, right, of }) => `Line A at ${a}, line B at ${b}. ${right} of ${of} points are right.`,
  },
  ru: {
    plane: 'Плоскость двух входов: x₁ растёт вправо, x₂ растёт вверх.',
    point: 'Пара входов. Стрелки двигают точку.',
    pointAt: (x, y) => `x₁ = ${x}, x₂ = ${y}`,
    lineA: 'Прямая нейрона A',
    lineB: 'Прямая нейрона B',
    lineAt: (letter, t) => `${letter}: x₁ + x₂ = ${t}`,
    wantYes: 'нужно 1',
    wantNo: 'нужно 0',
    right: (n, of) => `верно: ${n} из ${of}`,
    out: (o) => `ответ ${o}`,
    zeros: (n, of) => `нулей найдено: ${n} из ${of}`,
    zeroLine: 'сумма 0',
    w1: 'Вес w₁',
    w2: 'Вес w₂',
    bias: 'Смещение b',
    wA: 'Вес для A',
    wB: 'Вес для B',
    asOne: 'Пока один нейрон',
    notOne: 'Уже не один нейрон',
    bend: 'Изгиб после A и B',
    seen: 'Что видит C',
    saidStart: ({ right }) => `По нужную сторону прямой ${right} из 4 точек.`,
    saidSum: ({ x, y, s, out }) => `Входы ${x} и ${y}: сумма ${s}, ответ ${out}.`,
    saidTurn: ({ right, of }) => `Нужный ответ получают ${right} из ${of} точек.`,
    saidBend: ({ w1, w2, b }) => `Без изгиба сеть равна одному нейрону с весами ${w1} и ${w2} и смещением ${b}.`,
    saidBent: 'С изгибом граница сети составлена из кусков двух прямых.',
    saidThree: ({ a, b, right, of }) => `Прямая A на ${a}, прямая B на ${b}. Верно ${right} из ${of} точек.`,
  },
} satisfies PerLanguage<Words>
