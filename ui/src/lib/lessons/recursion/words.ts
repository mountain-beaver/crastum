// Words on the model. The code on it is pseudocode: its words are translated, names are not.
import type { PerLanguage } from '../types'
import type { FolderId } from './math'

export interface Words {
  pegs: readonly [string, string, string]
  pegHas: (peg: string, rings: string) => string
  empty: string
  rings: string
  moves: string
  fewest: (n: number) => string
  aside: (n: number) => string
  largest: string
  back: (n: number) => string
  lift: string
  put: string
  refused: string
  solved: (moves: number) => string
  longer: (least: number) => string
  restack: string
  fewerRings: string
  moreRings: string
  folders: Readonly<Record<FolderId, string>>
  files: (n: number) => string
  waits: string
  shut: string
  closeAll: string
  stopLine: string
  write: string
  writeBefore: string
  writeAfter: string
  stepLine: (step: number) => string
  startWith: string
  less: string
  more: string
  calls: string
  nothing: string
  written: string
  full: string
  ended: string
  stepOn: string
  runAll: string
  again: string
  memory: string
  marked: (n: number, times: number) => string
  markLess: string
  markMore: string
  callsCount: string
  treeLabel: (n: number) => string
  saidTower: (s: { left: string; middle: string; right: string; moves: number }) => string
  saidFolder: (name: string, total: number) => string
  saidCalls: (s: { depth: number; written: string }) => string
  saidTree: (s: { n: number; calls: number; memory: boolean }) => string
  saidStart: string
  atLimit: (n: number) => string
}

const ru = (n: number, one: string, few: string, many: string) =>
  n % 10 === 1 && n % 100 !== 11 ? one : n % 10 >= 2 && n % 10 <= 4 && (n % 100 < 12 || n % 100 > 14) ? few : many

export const words = {
  en: {
    pegs: ['left', 'middle', 'right'],
    pegHas: (peg, rings) => `${peg} peg: ${rings}`,
    empty: 'empty',
    rings: 'rings',
    moves: 'moves',
    fewest: (n) => `fewest: ${n}`,
    aside: (n) => `${n} aside`,
    largest: 'largest',
    back: (n) => `${n} back`,
    lift: 'Pick a peg to lift its top ring.',
    put: 'Now pick the peg to put it on.',
    refused: 'A larger ring cannot lie on a smaller one.',
    solved: (moves) => `Moved in ${moves}.`,
    longer: (least) => `Moved. ${least} moves are enough.`,
    restack: 'Start over',
    fewerRings: 'One ring less',
    moreRings: 'One ring more',
    folders: { root: 'disk', music: 'music', old: 'old', photos: 'photos', summer: 'summer', sea: 'sea', docs: 'school' },
    files: (n) => `${n} ${n === 1 ? 'file' : 'files'} of its own`,
    waits: 'waits',
    shut: 'open it',
    closeAll: 'Close all',
    stopLine: 'if n == 0: stop',
    write: 'write n',
    writeBefore: 'write n before the inner call',
    writeAfter: 'write n after the inner call',
    stepLine: (step) => `Step of the inner call: ${step}. Change it`,
    startWith: 'start with',
    less: 'Start lower',
    more: 'Start higher',
    calls: 'waiting calls',
    nothing: 'none',
    written: 'written',
    full: 'No room for another call.',
    ended: 'All calls have finished.',
    stepOn: 'Next step',
    runAll: 'Run',
    again: 'Again',
    memory: 'Remember answers',
    marked: (n, times) => `fib(${n}): ${times} ${times === 1 ? 'time' : 'times'}`,
    markLess: 'Mark a smaller number',
    markMore: 'Mark a larger number',
    callsCount: 'calls',
    treeLabel: (n) => `The tree of calls of fib(${n}). Every circle is one call.`,
    saidTower: ({ left, middle, right, moves }) => `Left: ${left}. Middle: ${middle}. Right: ${right}. Moves: ${moves}.`,
    saidFolder: (name, total) => `${name} holds ${total} ${total === 1 ? 'file' : 'files'} on all levels.`,
    saidCalls: ({ depth, written }) => `Waiting calls: ${depth}. Written: ${written}.`,
    saidTree: ({ n, calls, memory }) => `fib(${n}) takes ${calls} calls ${memory ? 'with' : 'without'} memory.`,
    saidStart: 'A tower of 10 rings on the left of three pegs.',
    atLimit: (n) => `${n} is the limit here`,
  },
  ru: {
    pegs: ['левый', 'средний', 'правый'],
    pegHas: (peg, rings) => `${peg} стержень: ${rings}`,
    empty: 'пусто',
    rings: 'колец',
    moves: 'ходов',
    fewest: (n) => `минимум: ${n}`,
    aside: (n) => `${n} в сторону`,
    largest: 'большое',
    back: (n) => `${n} обратно`,
    lift: 'Выбери стержень, чтобы снять верхнее кольцо.',
    put: 'Теперь выбери, куда его надеть.',
    refused: 'Большее кольцо нельзя класть на меньшее.',
    solved: (moves) => `Перенесено, ходов: ${moves}.`,
    longer: (least) => `Перенесено. Хватило бы и ${least}.`,
    restack: 'Сначала',
    fewerRings: 'Кольцом меньше',
    moreRings: 'Кольцом больше',
    folders: { root: 'диск', music: 'музыка', old: 'старое', photos: 'фото', summer: 'лето', sea: 'море', docs: 'учёба' },
    files: (n) => `своих файлов: ${n}`,
    waits: 'ждёт',
    shut: 'открой',
    closeAll: 'Закрыть всё',
    stopLine: 'если n == 0: стоп',
    write: 'напечатать n',
    writeBefore: 'напечатать n до внутреннего вызова',
    writeAfter: 'напечатать n после внутреннего вызова',
    stepLine: (step) => `Шаг внутреннего вызова: ${step}. Изменить`,
    startWith: 'начать с',
    less: 'Начать с меньшего',
    more: 'Начать с большего',
    calls: 'ждущие вызовы',
    nothing: 'нет',
    written: 'напечатано',
    full: 'Для нового вызова нет места.',
    ended: 'Все вызовы закончены.',
    stepOn: 'Шаг',
    runAll: 'Запустить',
    again: 'Ещё раз',
    memory: 'Запоминать ответы',
    marked: (n, times) => `fib(${n}): ${times} ${ru(times, 'раз', 'раза', 'раз')}`,
    markLess: 'Отметить число поменьше',
    markMore: 'Отметить число побольше',
    callsCount: 'вызовов',
    treeLabel: (n) => `Дерево вызовов fib(${n}). Каждый кружок обозначает один вызов.`,
    saidTower: ({ left, middle, right, moves }) => `Левый: ${left}. Средний: ${middle}. Правый: ${right}. Ходов: ${moves}.`,
    saidFolder: (name, total) => `В папке «${name}» на всех уровнях ${total} ${ru(total, 'файл', 'файла', 'файлов')}.`,
    saidCalls: ({ depth, written }) => `Ждущих вызовов: ${depth}. Напечатано: ${written}.`,
    saidTree: ({ n, calls, memory }) => `Для fib(${n}) ${memory ? 'с памятью' : 'без памяти'} нужно вызовов: ${calls}.`,
    saidStart: 'Башня из 10 колец на левом из трёх стержней.',
    atLimit: (n) => `здесь предел: ${n}`,
  },
} satisfies PerLanguage<Words>
