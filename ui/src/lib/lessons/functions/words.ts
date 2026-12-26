// Words on the model. Functions take numbers already written in the language on screen.
import type { PerLanguage } from '../types'

export interface Words {
  hillPlot: string
  circlePlot: string
  linePlot: string
  rule: string
  answer: string
  input: string
  inner: string
  target: string
  handleInput: string
  found: (n: string, of: string) => string
  inside: string
  outside: string
  answersHere: string
  boundary: string
  twoAnswers: string
  handleCut: string
  wayBack: (y: string) => string
  stepsGroup: string
  steps: Readonly<Record<'minus' | 'plus' | 'double' | 'halve', string>>
  output: (y: string) => string
  came: (z: string) => string
  mirror: string
  inverse: string
  saidStart: (moved: boolean) => string
  saidRecord: (x: string, y: string) => string
  saidShift: (rule: string, x: string, y: string) => string
  saidSingle: (x: string, count: string, cut: string) => string
  saidUndo: (x: string, y: string, way: string) => string
}

export const words = {
  en: {
    hillPlot: 'The graph of the machine: a hill.',
    circlePlot: 'A circle, a vertical line over one input, and a boundary below which the circle is erased.',
    linePlot: 'The graph of 2x + 1 and the diagonal y = x.',
    rule: 'the rule',
    answer: 'answer 3',
    input: 'input',
    inner: 'goes inside',
    target: 'target',
    handleInput: 'Input x',
    found: (n, of) => `found ${n} of ${of}`,
    inside: 'inside',
    outside: 'outside',
    answersHere: 'answers for this input',
    boundary: 'boundary',
    twoAnswers: 'two answers',
    handleCut: 'Boundary: everything below is erased',
    wayBack: (y) => `the way back from ${y}`,
    stepsGroup: 'Steps of the way back',
    steps: { minus: 'subtract 1', plus: 'add 1', double: 'multiply by 2', halve: 'divide by 2' },
    output: (y) => `output ${y}`,
    came: (z) => `came out ${z}`,
    mirror: 'y = x',
    inverse: 'the way back',
    saidStart: (moved) => (moved ? 'The hill has moved: its top is now over 2.' : 'A hill with its top over zero.'),
    saidRecord: (x, y) => `Input ${x}, output ${y}.`,
    saidShift: (rule, x, y) => `${rule}. Input ${x}, output ${y}.`,
    saidSingle: (x, count, cut) => `Input ${x}, answers: ${count}. Boundary at height ${cut}.`,
    saidUndo: (x, y, way) => `Input ${x}, output ${y}. Way back: ${way}.`,
  },
  ru: {
    hillPlot: 'График машины: холм.',
    circlePlot: 'Окружность, вертикаль над одним входом и граница, ниже которой окружность стёрта.',
    linePlot: 'График 2x + 1 и диагональ y = x.',
    rule: 'правило',
    answer: 'ответ 3',
    input: 'вход',
    inner: 'идёт внутрь',
    target: 'цель',
    handleInput: 'Вход x',
    found: (n, of) => `найдено ${n} из ${of}`,
    inside: 'внутри',
    outside: 'снаружи',
    answersHere: 'ответов на этот вход',
    boundary: 'граница',
    twoAnswers: 'два ответа',
    handleCut: 'Граница: всё, что ниже, стёрто',
    wayBack: (y) => `обратно из ${y}`,
    stepsGroup: 'Шаги обратной дороги',
    steps: { minus: 'вычесть 1', plus: 'прибавить 1', double: 'умножить на 2', halve: 'разделить на 2' },
    output: (y) => `ответ ${y}`,
    came: (z) => `получилось ${z}`,
    mirror: 'y = x',
    inverse: 'обратная',
    saidStart: (moved) => (moved ? 'Холм переехал: вершина теперь над 2.' : 'Холм с вершиной над нулём.'),
    saidRecord: (x, y) => `Вход ${x}, ответ ${y}.`,
    saidShift: (rule, x, y) => `${rule}. Вход ${x}, ответ ${y}.`,
    saidSingle: (x, count, cut) => `Вход ${x}, ответов: ${count}. Граница на высоте ${cut}.`,
    saidUndo: (x, y, way) => `Вход ${x}, ответ ${y}. Обратно: ${way}.`,
  },
} satisfies PerLanguage<Words>
