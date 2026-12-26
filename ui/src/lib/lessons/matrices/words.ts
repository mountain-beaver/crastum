// Words on the model. Functions take numbers and pairs already written in the language on screen.
import type { PerLanguage } from '../types'

export interface Words {
  guessing: string
  columns: string
  mixing: string
  ordering: string
  areas: string
  move: string
  result: string
  area: string
  flipped: string
  flat: string
  flag: string
  target: string
  turn: string
  stretch: string
  first: string
  countAcross: string
  countUp: string
  spot: string
  tipOne: string
  tipTwo: string
  point: string
  guess: string
  saidGuess: (s: { spot: string; moved: boolean }) => string
  saidColumns: (s: { i: string; j: string }) => string
  saidMix: (s: { x: string; y: string; end: string }) => string
  saidOrder: (s: { moves: number; i: string; j: string }) => string
  saidArea: (s: { i: string; j: string; area: string }) => string
}

export const words = {
  en: {
    guessing: 'A plane with the two unit arrows, the places where they will land and a point. Drag your marker to where the point will go.',
    columns: 'The plane moved by your matrix. Drag the tips of the two columns or use the arrow keys.',
    mixing: 'So many first columns and so many second ones, tip to tail. Set the two counts with the sliders.',
    ordering: 'A letter F and two moves that can be made one after another. The dashed outline is the target.',
    areas: 'The unit square and its image under your matrix. Drag the tips of the two columns or use the arrow keys.',
    move: 'matrix',
    result: 'both moves as one',
    area: 'det M',
    flipped: 'turned over',
    flat: 'flat',
    flag: 'flag',
    target: 'target',
    turn: 'Turn a quarter',
    stretch: 'Stretch sideways ×2',
    first: 'one move of 2',
    countAcross: 'x, first columns',
    countUp: 'y, second columns',
    spot: 'your guess',
    tipOne: 'Tip of the first column',
    tipTwo: 'Tip of the second column',
    point: 'the point',
    guess: 'Your guess for the point',
    saidGuess: ({ spot, moved }) => (moved ? `The plane has moved. The point (1, 2) landed at (0, 3); your guess is ${spot}.` : `The first arrow will land at (2, 1), the second at (−1, 1). Your guess for the point (1, 2) is ${spot}.`),
    saidColumns: ({ i, j }) => `The first column is ${i}, the second ${j}.`,
    saidMix: ({ x, y, end }) => `${x} first columns and ${y} second columns end at ${end}. The flag is at (5, 1).`,
    saidOrder: ({ moves, i, j }) => `${moves} of 2 moves. The columns are now ${i} and ${j}.`,
    saidArea: ({ i, j, area }) => `Columns ${i} and ${j}. The determinant is ${area}.`,
  },
  ru: {
    guessing: 'Плоскость с двумя единичными стрелками, местами, куда они придут, и точкой. Перетащи белый кружок туда, куда придёт точка.',
    columns: 'Плоскость после твоей матрицы. Тяни концы двух столбцов или двигай их стрелками клавиатуры.',
    mixing: 'Сколько-то первых столбцов и сколько-то вторых, один за другим. Задай два числа ползунками.',
    ordering: 'Буква F и два движения, которые делают одно за другим. Пунктиром отмечена цель.',
    areas: 'Единичный квадрат и то, во что его превращает твоя матрица. Тяни концы двух столбцов или двигай их стрелками клавиатуры.',
    move: 'матрица',
    result: 'оба движения разом',
    area: 'det M',
    flipped: 'перевёрнуто',
    flat: 'сплющено',
    flag: 'флажок',
    target: 'цель',
    turn: 'Повернуть на 90°',
    stretch: 'Растянуть вширь ×2',
    first: 'ход 1 из 2',
    countAcross: 'x, первых столбцов',
    countUp: 'y, вторых столбцов',
    spot: 'твоя догадка',
    tipOne: 'Конец первого столбца',
    tipTwo: 'Конец второго столбца',
    point: 'точка',
    guess: 'Твоя догадка о точке',
    saidGuess: ({ spot, moved }) => (moved ? `Плоскость сдвинулась. Точка (1; 2) пришла в (0; 3), твоя догадка ${spot}.` : `Первая стрелка придёт в (2; 1), вторая в (−1; 1). Твоя догадка о точке (1; 2): ${spot}.`),
    saidColumns: ({ i, j }) => `Первый столбец ${i}, второй ${j}.`,
    saidMix: ({ x, y, end }) => `Первых столбцов ${x}, вторых ${y}, конец в точке ${end}. Флажок в точке (5; 1).`,
    saidOrder: ({ moves, i, j }) => `Ходов ${moves} из 2. Столбцы сейчас ${i} и ${j}.`,
    saidArea: ({ i, j, area }) => `Столбцы ${i} и ${j}. Определитель равен ${area}.`,
  },
} satisfies PerLanguage<Words>
