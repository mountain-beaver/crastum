// Words on the model and spoken for it. Numbers come in as written for the language on screen.
import type { PerLanguage } from '../types'

export interface Words {
  boardLabel: string
  records: string
  next: string
  placed: string
  looks: string
  average: string
  longest: string
  rule: (cells: number) => string
  sum: (key: number, cells: number, times: number, left: number) => string
  tapCell: (key: number) => string
  allPlaced: string
  wrong: (key: number, cell: number, cells: number) => string
  found: (key: number, looks: number) => string
  tapKey: string
  moved: (moved: number, all: number) => string
  counts: (keys: number, cells: number) => string
  there: (key: number) => string
  chainFull: string
  tableFull: (keys: number) => string
  noMoreKeys: string
  mostCells: (cells: number) => string
  newKey: string
  put: string
  again: string
  add: string
  double: string
  cellsDial: string
  cell: (cell: number, keys: string) => string
  empty: string
  findKey: (key: number) => string
  saidStart: (guessed: boolean) => string
  saidTable: (table: string) => string
}

export const words = {
  en: {
    boardLabel: 'A hash table: numbered cells, each with the keys the rule sent there.',
    records: 'keys',
    next: 'key to put in',
    placed: 'keys in place',
    looks: 'looks',
    average: 'looks on average',
    longest: 'longest search',
    rule: (cells) => `cell = remainder of key ÷ ${cells}`,
    sum: (key, cells, times, left) => `${key} ÷ ${cells} = ${times}, remainder ${left}`,
    tapCell: (key) => `Tap the cell that ${key} belongs to.`,
    allPlaced: 'All four keys are in their cells.',
    wrong: (key, cell, cells) => `Not cell ${cell}. Take ${cells} away from ${key} until less than ${cells} is left.`,
    found: (key, looks) => `${key} found. Looks: ${looks}.`,
    tapKey: 'Tap a key to search for it.',
    moved: (moved, all) => `Keys that changed cell: ${moved} of ${all}.`,
    counts: (keys, cells) => `keys ${keys}, cells ${cells}`,
    there: (key) => `${key} is in the table already.`,
    chainFull: 'The model has no more room in that cell.',
    tableFull: (keys) => `The model holds no more than ${keys} keys.`,
    noMoreKeys: 'The model has no more keys.',
    mostCells: (cells) => `${cells} cells are the most here.`,
    newKey: 'New key',
    put: 'Put it in',
    again: 'Start again',
    add: 'Add a key',
    double: 'Cells × 2',
    cellsDial: 'Number of cells',
    cell: (cell, keys) => `Cell ${cell}: ${keys}`,
    empty: 'empty',
    findKey: (key) => `Search for ${key}`,
    saidStart: (guessed) => (guessed ? '157 leaves 13 after division by 16. It is found in cell 13 with one look.' : 'A table of 16 cells with keys in them.'),
    saidTable: (table) => `The table now: ${table}.`,
  },
  ru: {
    boardLabel: 'Хеш-таблица: пронумерованные ячейки, в каждой ключи, которые туда направило правило.',
    records: 'ключей',
    next: 'положи ключ',
    placed: 'ключей на месте',
    looks: 'взглядов',
    average: 'взглядов в среднем',
    longest: 'самый долгий поиск',
    rule: (cells) => `ячейка = остаток от деления на ${cells}`,
    sum: (key, cells, times, left) => `${key} : ${cells} = ${times}, остаток ${left}`,
    tapCell: (key) => `Нажми на ячейку, в которую идёт ${key}.`,
    allPlaced: 'Все четыре ключа лежат в своих ячейках.',
    wrong: (key, cell, cells) => `Не в ячейку ${cell}. Вычитай из ${key} по ${cells}, пока не останется меньше ${cells}.`,
    found: (key, looks) => `${key} найден. Взглядов: ${looks}.`,
    tapKey: 'Нажми на ключ, чтобы найти его.',
    moved: (moved, all) => `Сменили ячейку: ${moved} из ${all}.`,
    counts: (keys, cells) => `ключей ${keys}, ячеек ${cells}`,
    there: (key) => `${key} уже есть в таблице.`,
    chainFull: 'На модели в этой ячейке больше нет места.',
    tableFull: (keys) => `На модели помещается не больше ${keys} ключей.`,
    noMoreKeys: 'Ключи на модели кончились.',
    mostCells: (cells) => `Больше ${cells} ячеек здесь не бывает.`,
    newKey: 'Новый ключ',
    put: 'Положить',
    again: 'Заново',
    add: 'Добавить ключ',
    double: 'Ячеек × 2',
    cellsDial: 'Число ячеек',
    cell: (cell, keys) => `Ячейка ${cell}: ${keys}`,
    empty: 'пусто',
    findKey: (key) => `Найти ${key}`,
    saidStart: (guessed) => (guessed ? 'Остаток от деления 157 на 16 равен 13. Ключ найден в ячейке 13 за один взгляд.' : 'Таблица из 16 ячеек, в них лежат ключи.'),
    saidTable: (table) => `Сейчас в таблице: ${table}.`,
  },
} satisfies PerLanguage<Words>
