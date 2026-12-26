// Words on the model. Functions take numbers already written in the language on screen.
import type { PerLanguage } from '../types'

export interface Words {
  line: string
  curve: string
  minutes: string
  prediction: string
  predictionAt: (p: string) => string
  squares: string
  lengths: string
  byLengths: string
  bySquares: string
  guessed: string
  loss: string
  left: (sum: string) => string
  right: (sum: string) => string
  countLeft: (n: number) => string
  countRight: (n: number) => string
  farName: string
  farAt: (v: string) => string
  bestBySquares: string
  bestByLengths: string
  level: (loss: string) => string
  lossAxis: string
  saidSquares: (p: string, sum: string) => string
  saidLengths: (p: string, sum: string) => string
  saidWild: (far: string, mean: string, median: string) => string
}

export const words = {
  en: {
    line: 'Five true answers on a number line, and a prediction to compare them with.',
    curve: 'The sum of squared misses for every prediction. Drag the point or use the arrow keys.',
    minutes: 'minutes',
    prediction: 'Prediction',
    predictionAt: (p) => `prediction ${p}`,
    squares: 'Sum of squares',
    lengths: 'Sum of lengths',
    byLengths: 'lengths',
    bySquares: 'squares',
    guessed: 'predictions',
    loss: 'Loss',
    left: (sum) => `left ${sum}`,
    right: (sum) => `right ${sum}`,
    countLeft: (n) => `${n} below`,
    countRight: (n) => `${n} above`,
    farName: 'The farthest answer',
    farAt: (v) => `answer ${v}`,
    bestBySquares: 'By squares',
    bestByLengths: 'By lengths',
    level: (loss) => `loss ${loss}`,
    lossAxis: 'sum of squares',
    saidSquares: (p, sum) => `Prediction ${p}: the squares add up to ${sum}.`,
    saidLengths: (p, sum) => `Prediction ${p}: the lengths add up to ${sum}.`,
    saidWild: (far, mean, median) => `The farthest answer is ${far}. Best by squares ${mean}, best by lengths ${median}.`,
  },
  ru: {
    line: 'Пять настоящих ответов на числовой прямой и предсказание, которое с ними сравнивают.',
    curve: 'Сумма квадратов промахов при каждом предсказании. Перетащи точку или двигай её стрелками.',
    minutes: 'минуты',
    prediction: 'Предсказание',
    predictionAt: (p) => `предсказание ${p}`,
    squares: 'Сумма квадратов',
    lengths: 'Сумма длин',
    byLengths: 'длины',
    bySquares: 'квадраты',
    guessed: 'предсказания',
    loss: 'Ошибка',
    left: (sum) => `слева ${sum}`,
    right: (sum) => `справа ${sum}`,
    countLeft: (n) => `${n} меньше`,
    countRight: (n) => `${n} больше`,
    farName: 'Самый далёкий ответ',
    farAt: (v) => `ответ ${v}`,
    bestBySquares: 'По квадратам',
    bestByLengths: 'По длинам',
    level: (loss) => `ошибка ${loss}`,
    lossAxis: 'сумма квадратов',
    saidSquares: (p, sum) => `Предсказание ${p}: сумма квадратов ${sum}.`,
    saidLengths: (p, sum) => `Предсказание ${p}: сумма длин ${sum}.`,
    saidWild: (far, mean, median) => `Самый далёкий ответ ${far}. Лучшее по квадратам ${mean}, по длинам ${median}.`,
  },
} satisfies PerLanguage<Words>
