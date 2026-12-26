// The pieces of the toy texts and the words on the model, each language with its own sentences.
import type { PerLanguage } from '../types'

export interface Words {
  /** The nine pieces of the vocabulary. */
  pieces: readonly string[]
  /** «five», «minus», «two», «equals». */
  sum: readonly string[]
  moon: string
  cheese: string
  rock: string
  loop: string
  steps: string
  plane: string
  layersPlane: string
  table: string
  stages: readonly [string, string, string, string, string]
  stagesName: string
  next: string
  again: string
  runN: (n: string) => string
  gives: string
  vocabulary: string
  piece: string
  number: string
  word: string
  place: string
  start: string
  takes: string
  addsTo: (piece: string) => string
  atStart: string
  attention: string
  net: string
  total: string
  score: string
  share: string
  choose: string
  rest: (n: string) => string
  withPlaces: string
  without: string
  placesGroup: string
  sumName: (n: string) => string
  same: string
  different: string
  layers: string
  adds: string
  replaces: string
  modeGroup: string
  length: string
  pairs: string
  tales: string
  books: string
  taleLine: string
  bookLine: string
  library: string
  saidRun: (s: { text: string; list: string }) => string
  saidOrder: (s: { a: string; b: string; same: string }) => string
  saidLayers: (s: { n: string; list: string }) => string
  saidPairs: (s: { n: string; pairs: string }) => string
  saidLibrary: (s: { cheese: string; rock: string }) => string
}

export const words = {
  en: {
    pieces: ['A cat', 'lies', 'on', 'the sofa', 'the roof', 'and', 'sleeps', 'watches', '.'],
    sum: ['five', 'minus', 'two', 'is'],
    moon: 'The Moon is made of',
    cheese: 'cheese',
    rock: 'rock',
    loop: 'The loop of the model, stage by stage',
    steps: 'Pieces of the text as points on a plane, and what is added to them as arrows',
    plane: 'Two ways of the last piece on a plane, one for each sentence',
    layersPlane: 'Three pieces as points on a plane and their way through the layers',
    table: 'The table of pairs: each piece with itself and every earlier one',
    stages: ['pieces', 'numbers', 'attention', 'network', 'shares'],
    stagesName: 'Stage of the loop',
    next: 'Next stage',
    again: 'Start over',
    runN: (n) => `run ${n}`,
    gives: 'gives',
    vocabulary: 'The whole vocabulary',
    piece: 'piece',
    number: 'no.',
    word: 'word',
    place: 'place',
    start: 'sum',
    takes: 'taken',
    addsTo: (piece) => `added to “${piece}”`,
    atStart: 'at the start',
    attention: 'attention adds',
    net: 'the network adds',
    total: 'at the end',
    score: 'score',
    share: 'share',
    choose: 'Choose the next piece',
    rest: (n) => `${n} more`,
    withPlaces: 'with places',
    without: 'without',
    placesGroup: 'Numbers of places',
    sumName: (n) => `sentence ${n}`,
    same: 'the same numbers',
    different: 'different numbers',
    layers: 'layers',
    adds: 'adds',
    replaces: 'replaces',
    modeGroup: 'What a layer does with its result',
    length: 'pieces in the text',
    pairs: 'pairs',
    tales: 'lines from tales',
    books: 'lines from textbooks',
    taleLine: 'tale',
    bookLine: 'textbook',
    library: 'All the texts this model has seen',
    saidRun: ({ text, list }) => `Text: ${text} Shares for the next piece: ${list}.`,
    saidOrder: ({ a, b, same }) => `The last piece of the first sentence ends at ${a}, of the second at ${b}: ${same}.`,
    saidLayers: ({ n, list }) => `Layers: ${n}. The pieces are at ${list}.`,
    saidPairs: ({ n, pairs }) => `${n} pieces, ${pairs} pairs.`,
    saidLibrary: ({ cheese, rock }) => `Share of cheese ${cheese}, share of rock ${rock}.`,
  },
  ru: {
    pieces: ['Кот', 'лежит', 'на', 'диване', 'крыше', 'и', 'спит', 'смотрит', '.'],
    sum: ['пять', 'минус', 'два', 'равно'],
    moon: 'Луна сделана из',
    cheese: 'сыра',
    rock: 'камня',
    loop: 'Петля модели по этапам',
    steps: 'Кусочки текста точками на плоскости, а прибавки к ним стрелками',
    plane: 'Два пути последнего кусочка на плоскости, по одному на каждую фразу',
    layersPlane: 'Три кусочка точками на плоскости и их путь через слои',
    table: 'Таблица пар: каждый кусочек с собой и со всеми, что раньше',
    stages: ['кусочки', 'числа', 'внимание', 'сеть', 'доли'],
    stagesName: 'Этап петли',
    next: 'Следующий этап',
    again: 'Сначала',
    runN: (n) => `прогон ${n}`,
    gives: 'даёт',
    vocabulary: 'Весь словарь',
    piece: 'кусочек',
    number: '№',
    word: 'слово',
    place: 'место',
    start: 'сумма',
    takes: 'взято',
    addsTo: (piece) => `прибавка к «${piece}»`,
    atStart: 'в начале',
    attention: 'внимание прибавляет',
    net: 'сеть прибавляет',
    total: 'в конце',
    score: 'балл',
    share: 'доля',
    choose: 'Выбери следующий кусочек',
    rest: (n) => `ещё ${n}`,
    withPlaces: 'с местами',
    without: 'без мест',
    placesGroup: 'Числа мест',
    sumName: (n) => `фраза ${n}`,
    same: 'числа одинаковые',
    different: 'числа разные',
    layers: 'слоёв',
    adds: 'прибавлять',
    replaces: 'заменять',
    modeGroup: 'Что слой делает с результатом',
    length: 'кусочков в тексте',
    pairs: 'пар',
    tales: 'строк из сказок',
    books: 'строк из учебников',
    taleLine: 'сказка',
    bookLine: 'учебник',
    library: 'Все тексты, что видела эта модель',
    saidRun: ({ text, list }) => `Текст: ${text} Доли следующего кусочка: ${list}.`,
    saidOrder: ({ a, b, same }) => `Последний кусочек первой фразы приходит в ${a}, второй в ${b}: ${same}.`,
    saidLayers: ({ n, list }) => `Слоёв: ${n}. Кусочки стоят в точках ${list}.`,
    saidPairs: ({ n, pairs }) => `Кусочков ${n}, пар ${pairs}.`,
    saidLibrary: ({ cheese, rock }) => `Доля «сыра» ${cheese}, доля «камня» ${rock}.`,
  },
} satisfies PerLanguage<Words>

/** Pieces written one after another: no space before the full stop. */
export const sentence = (pieces: readonly string[], text: readonly number[]): string => text.map((w) => pieces[w]).join(' ').replace(/ \.$/, '.')
