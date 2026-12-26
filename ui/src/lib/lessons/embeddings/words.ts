// Words on the model. Functions take numbers already written in the language on screen.
import type { PerLanguage } from '../types'
import type { Place } from './math'

export interface Words {
  plot: string
  learned: string
  feed: string
  repair: string
  cat: string
  dog: string
  bus: string
  tram: string
  moped: string
  hamster: string
  keyboard: string
  mouse: string
  kitten: string
  glim: string
  places: Readonly<Record<Place, string>>
  counts: (word: string, feed: string, repair: string) => string
  unplaced: string
  held: (word: string) => string
  end: string
  alike: (v: string) => string
  apart: (v: string) => string
  noDirection: string
  to: (word: string, v: string) => string
  step: string
  closest: (word: string) => string
  from: string
  fromWord: Readonly<Record<'horse' | 'sheep', string>>
  computer: string
  percent: (n: string) => string
  saidEnd: (word: string) => string
}

export const words = {
  en: {
    plot: 'A map of words: how often each stands near “feed” and near “repair”.',
    learned: 'A learned map of words; its two directions have no names.',
    feed: 'near “feed”',
    repair: 'near “repair”',
    cat: 'cat',
    dog: 'dog',
    bus: 'bus',
    tram: 'tram',
    moped: 'moped',
    hamster: 'hamster',
    keyboard: 'keyboard',
    mouse: 'mouse',
    kitten: 'kitten',
    glim: 'glim',
    places: { cat: 'cat', kitten: 'kitten', dog: 'dog', puppy: 'puppy', horse: 'horse', foal: 'foal', sheep: 'sheep', lamb: 'lamb', wool: 'wool' },
    counts: (word, feed, repair) => `${word}: feed ${feed}, repair ${repair}`,
    unplaced: 'Four words, not yet placed.',
    held: (word) => `Place of “${word}”`,
    end: 'End of the step',
    alike: (v) => `likeness to cat ${v}`,
    apart: (v) => `distance ${v}`,
    noDirection: 'no counts, no direction',
    to: (word, v) => `to ${word} ${v}`,
    step: 'the same step',
    closest: (word) => `closest word: ${word}`,
    from: 'Start of the step',
    fromWord: { horse: 'From horse', sheep: 'From sheep' },
    computer: 'Computer magazines among the texts',
    percent: (n) => `${n}%`,
    saidEnd: (word) => `The closest word here is ${word}.`,
  },
  ru: {
    plot: 'Карта слов: как часто каждое стоит рядом с «кормить» и с «чинить».',
    learned: 'Обученная карта слов: у двух её направлений нет названий.',
    feed: 'рядом с «кормить»',
    repair: 'рядом с «чинить»',
    cat: 'кот',
    dog: 'пёс',
    bus: 'автобус',
    tram: 'трамвай',
    moped: 'мопед',
    hamster: 'хомяк',
    keyboard: 'клавиатура',
    mouse: 'мышь',
    kitten: 'котёнок',
    glim: 'глим',
    places: { cat: 'кот', kitten: 'котёнок', dog: 'пёс', puppy: 'щенок', horse: 'конь', foal: 'жеребёнок', sheep: 'овца', lamb: 'ягнёнок', wool: 'шерсть' },
    counts: (word, feed, repair) => `${word}: кормить ${feed}, чинить ${repair}`,
    unplaced: 'Четыре слова, пока без мест.',
    held: (word) => `Место слова «${word}»`,
    end: 'Конец шага',
    alike: (v) => `сходство с котом ${v}`,
    apart: (v) => `расстояние ${v}`,
    noDirection: 'нет счёта, нет направления',
    to: (word, v) => `${word}: ${v}`,
    step: 'тот же шаг',
    closest: (word) => `ближайшее слово: ${word}`,
    from: 'Начало шага',
    fromWord: { horse: 'От коня', sheep: 'От овцы' },
    computer: 'Доля компьютерных журналов в текстах',
    percent: (n) => `${n}%`,
    saidEnd: (word) => `Ближайшее слово здесь: ${word}.`,
  },
} satisfies PerLanguage<Words>
