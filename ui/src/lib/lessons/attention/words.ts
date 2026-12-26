// The sentence and the words on the model. Each language has its own sentence, in seven pieces in
// the same order of parts: the first thing, what failed, the second thing, because, it, too, size.
import type { PerLanguage } from '../types'

export interface Words {
  sentence: readonly string[]
  /** The other last word. */
  small: string
  /** The three words that «it» compares with: first thing, second thing, what failed. */
  names: readonly [string, string, string]
  /** The two made-up traits of a content. */
  traits: readonly [string, string]
  rows: string
  plane: string
  grid: string
  lastWord: string
  sight: string
  all: string
  back: string
  headGroup: string
  headOne: (n: string) => string
  asks: string
  question: string
  tipQuestion: string
  word: string
  label: string
  score: string
  share: string
  content: string
  fresh: string
  hidden: string
  saidRow: (s: { word: string; list: string }) => string
  saidAsk: (s: { q: string; list: string; a: string; b: string }) => string
  saidGrid: (s: { word: string; list: string }) => string
}

export const words = {
  en: {
    sentence: ['The trophy', 'does not fit', 'in the suitcase', 'because', 'it', 'is too', 'big'],
    small: 'small',
    names: ['trophy', 'suitcase', 'does not fit'],
    traits: ['gold', 'leather'],
    rows: 'The words of the sentence. Choose one to see how much it takes from each.',
    plane: 'The labels of three words and the question of “it” as arrows. Drag the tip of the question or use the arrow keys.',
    grid: 'A table of shares: each row is a word, each column the word it takes from.',
    lastWord: 'Last word',
    sight: 'What a word sees',
    all: 'all words',
    back: 'only earlier',
    headGroup: 'Head',
    headOne: (n) => `head ${n}`,
    asks: 'asks',
    question: 'question',
    tipQuestion: 'Tip of the question arrow',
    word: 'word',
    label: 'label',
    score: 'score',
    share: 'share',
    content: 'content',
    fresh: 'new “it”',
    hidden: 'hidden word',
    saidRow: ({ word, list }) => `“${word}” takes: ${list}.`,
    saidAsk: ({ q, list, a, b }) => `Question ${q}. Shares: ${list}. New “it”: gold ${a}, leather ${b}.`,
    saidGrid: ({ word, list }) => `Row of “${word}”: ${list}.`,
  },
  ru: {
    sentence: ['Кот', 'не влез', 'в ящик,', 'потому что', 'он', 'слишком', 'большой'],
    small: 'маленький',
    names: ['кот', 'ящик', 'не влез'],
    traits: ['живое', 'из досок'],
    rows: 'Слова фразы. Выбери одно, чтобы увидеть, сколько оно берёт у каждого.',
    plane: 'Стрелками показаны ярлыки трёх слов и вопрос слова «он». Тяни конец вопроса или двигай его стрелками клавиатуры.',
    grid: 'Таблица долей: в строке слово, в столбцах те, у кого оно берёт.',
    lastWord: 'Последнее слово',
    sight: 'Что видит слово',
    all: 'всю фразу',
    back: 'только назад',
    headGroup: 'Голова',
    headOne: (n) => `голова ${n}`,
    asks: 'спрашивает',
    question: 'вопрос',
    tipQuestion: 'Конец стрелки вопроса',
    word: 'слово',
    label: 'ярлык',
    score: 'балл',
    share: 'доля',
    content: 'содержимое',
    fresh: 'новый «он»',
    hidden: 'слово закрыто',
    saidRow: ({ word, list }) => `«${word}» берёт: ${list}.`,
    saidAsk: ({ q, list, a, b }) => `Вопрос ${q}. Доли: ${list}. Новый «он»: живое ${a}, из досок ${b}.`,
    saidGrid: ({ word, list }) => `Строка «${word}»: ${list}.`,
  },
} satisfies PerLanguage<Words>
