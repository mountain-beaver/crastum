// Words on the model. Functions take numbers already written in the language on screen.
import type { PerLanguage } from '../types'

export interface Words {
  square: string
  chain: string
  stack: string
  areaRate: string
  perSecond: string
  cm: (n: string) => string
  growing: string
  oneLine: string
  handleStep: string
  linkU: string
  linkY: string
  dialX: string
  factorDial: string
  passed: string
  arrives: string
  found: string
  ofTwo: (n: number) => string
  times: (n: string) => string
  linkButton: (name: string, factor: string) => string
  linkGroup: string
  saidSquare: (guessed: boolean) => string
  saidChain: (rows: readonly { name: string; step: string }[]) => string
  saidLayers: (w: string, end: string) => string
}

export const words = {
  en: {
    square: 'A square whose side grows with time.',
    chain: 'Number lines under each other: a step on the first one and the steps it causes below.',
    stack: 'Bars: how long a step is before the first layer and after each of ten layers.',
    areaRate: 'The area grows',
    perSecond: 'cm²/s',
    cm: (n) => `${n} cm`,
    growing: '+2 cm each second',
    oneLine: 'side of the square',
    handleStep: 'End of the step of x',
    linkU: 'du : dx',
    linkY: 'dy : du',
    dialX: 'x',
    factorDial: 'factor of each layer',
    passed: 'layers passed',
    arrives: 'At the end',
    found: 'Found',
    ofTwo: (n) => `${n} of 2`,
    times: (n) => `× ${n}`,
    linkButton: (name, factor) => `Factor of ${name} is ${factor}. Press for the next one.`,
    linkGroup: 'Factors of the three links',
    saidSquare: (guessed) => (guessed ? 'The side grew by 0.5 centimetres. Two strips of 2.5 square centimetres and a corner of 0.25 were added.' : 'A square with a side of 5 centimetres. The side grows by 2 centimetres each second.'),
    saidChain: (rows) => rows.map((r) => `${r.name}, step ${r.step}`).join('; ') + '.',
    saidLayers: (w, end) => `Each layer multiplies by ${w}. After ten layers the step is ${end} times as long as at the start.`,
  },
  ru: {
    square: 'Квадрат, сторона которого растёт со временем.',
    chain: 'Числовые прямые одна под другой: шаг на первой и вызванные им шаги ниже.',
    stack: 'Столбики: длина шага перед первым слоем и после каждого из десяти слоёв.',
    areaRate: 'Площадь растёт',
    perSecond: 'см²/с',
    cm: (n) => `${n} см`,
    growing: '+2 см в секунду',
    oneLine: 'сторона квадрата',
    handleStep: 'Конец шага x',
    linkU: 'du : dx',
    linkY: 'dy : du',
    dialX: 'x',
    factorDial: 'множитель слоя',
    passed: 'пройдено слоёв',
    arrives: 'В конце',
    found: 'Найдено',
    ofTwo: (n) => `${n} из 2`,
    times: (n) => `× ${n}`,
    linkButton: (name, factor) => `Множитель звена ${name} равен ${factor}. Нажми, чтобы взять следующий.`,
    linkGroup: 'Множители трёх звеньев',
    saidSquare: (guessed) => (guessed ? 'Сторона выросла на 0,5 сантиметра. Прибавились две полосы по 2,5 квадратных сантиметра и уголок 0,25.' : 'Квадрат со стороной 5 сантиметров. Сторона растёт на 2 сантиметра в секунду.'),
    saidChain: (rows) => rows.map((r) => `${r.name}, шаг ${r.step}`).join('; ') + '.',
    saidLayers: (w, end) => `Каждый слой умножает на ${w}. После десяти слоёв шаг равен ${end} от начального.`,
  },
} satisfies PerLanguage<Words>
