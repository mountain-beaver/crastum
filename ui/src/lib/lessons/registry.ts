// Every built-in lesson (D-122). A lesson is its folder here, its pack in packs/lessons/ (listed
// once in packs/builtin.rs) and one entry below. Content and models load when a lesson opens.
import type { LessonEntry } from './types'

export const LESSONS = {
  // functions
  functions: {
    subject: 'mathematics',
    minutes: 10,
    title: { en: 'What a function is', ru: 'Что такое функция' },
    about: { en: 'A machine with one answer for each input.', ru: 'Машина, у которой на каждый вход один ответ.' },
    next: 'derivative',
    load: () => import('./functions'),
    pack: { ru: () => import('./functions/pack.ru') },
  },
  // derivative
  derivative: {
    subject: 'mathematics',
    minutes: 10,
    title: {
      en: 'The derivative as slope',
      ru: 'Производная как наклон',
      de: 'Die Ableitung als Steigung',
      es: 'La derivada como pendiente',
      'pt-BR': 'A derivada como inclinação',
    },
    about: {
      en: 'How fast is it going at one single instant?',
      ru: 'Какая скорость ровно в одно мгновение?',
      de: 'Wie schnell ist etwas in einem einzigen Augenblick?',
      es: '¿A qué velocidad va en un instante exacto?',
      'pt-BR': 'Qual é a velocidade em um único instante?',
    },
    next: 'chain-rule',
    load: () => import('./derivative'),
    pack: {
      ru: () => import('./derivative/pack.ru'),
      de: () => import('./derivative/pack.de'),
      es: () => import('./derivative/pack.es'),
      'pt-BR': () => import('./derivative/pack.pt-BR'),
    },
  },
  // chain-rule
  'chain-rule': {
    subject: 'mathematics',
    minutes: 10,
    title: { en: 'The chain rule', ru: 'Цепное правило' },
    about: { en: 'One rate drives another: do they add or multiply?', ru: 'Скорости по цепочке складываются или умножаются?' },
    next: 'integral',
    load: () => import('./chain-rule'),
    pack: { ru: () => import('./chain-rule/pack.ru') },
  },
  // integral
  integral: {
    subject: 'mathematics',
    minutes: 10,
    title: { en: 'The integral as area', ru: 'Интеграл как площадь' },
    about: { en: 'From speed alone: how far did it get?', ru: 'Известна только скорость. Далеко ли убежал?' },
    next: 'vectors',
    load: () => import('./integral'),
    pack: { ru: () => import('./integral/pack.ru') },
  },
  // vectors
  vectors: {
    subject: 'mathematics',
    minutes: 10,
    title: { en: 'Vectors', ru: 'Векторы' },
    about: { en: 'Does a current make the river wider?', ru: 'Долгий ли путь через реку с течением?' },
    next: 'matrices',
    load: () => import('./vectors'),
    pack: { ru: () => import('./vectors/pack.ru') },
  },
  // matrices
  matrices: {
    subject: 'mathematics',
    minutes: 10,
    title: { en: 'Matrices', ru: 'Матрицы' },
    about: { en: 'Two arrows that move the whole plane.', ru: 'Две стрелки, которые двигают всю плоскость.' },
    next: 'eigenvectors',
    load: () => import('./matrices'),
    pack: { ru: () => import('./matrices/pack.ru') },
  },
  // eigenvectors
  eigenvectors: {
    subject: 'mathematics',
    minutes: 10,
    title: { en: 'Eigenvectors', ru: 'Собственные векторы' },
    about: { en: 'Which arrows does a move leave unturned?', ru: 'Какие стрелки движение не поворачивает?' },
    next: 'exponential',
    load: () => import('./eigenvectors'),
    pack: { ru: () => import('./eigenvectors/pack.ru') },
  },
  // exponential
  exponential: {
    subject: 'mathematics',
    minutes: 10,
    title: { en: 'Exponential and logarithm', ru: 'Экспонента и логарифм' },
    about: { en: 'Equal steps that multiply instead of adding.', ru: 'Равные шаги, которые умножают, а не прибавляют.' },
    next: 'probability',
    load: () => import('./exponential'),
    pack: { ru: () => import('./exponential/pack.ru') },
  },
  // probability
  probability: {
    subject: 'mathematics',
    minutes: 10,
    title: { en: 'Probability', ru: 'Вероятность' },
    about: { en: 'Five heads in a row: is tails due now?', ru: 'Пять орлов подряд: пора ли выпасть решке?' },
    next: 'bayes',
    load: () => import('./probability'),
    pack: { ru: () => import('./probability/pack.ru') },
  },
  // bayes
  bayes: {
    subject: 'mathematics',
    minutes: 10,
    title: { en: "Bayes' rule", ru: 'Формула Байеса' },
    about: { en: 'A good test says yes. Is it likely to be right?', ru: 'Хороший тест сказал «да». Верить ему?' },
    next: 'linear-regression',
    load: () => import('./bayes'),
    pack: { ru: () => import('./bayes/pack.ru') },
  },
  // linear-regression
  'linear-regression': {
    subject: 'ai',
    minutes: 10,
    title: { en: 'Linear regression', ru: 'Линейная регрессия' },
    about: { en: 'A line through the data, and how far to believe it.', ru: 'Прямая по точкам и насколько ей верить.' },
    next: 'loss',
    load: () => import('./linear-regression'),
    pack: { ru: () => import('./linear-regression/pack.ru') },
  },
  // loss
  loss: {
    subject: 'ai',
    minutes: 10,
    title: { en: 'The loss function', ru: 'Функция потерь' },
    about: { en: 'One number for how wrong a model is, and why the way of counting matters.', ru: 'Насколько модель неправа, одним числом, и почему важно, как его считать.' },
    next: 'gradient-descent',
    load: () => import('./loss'),
    pack: { ru: () => import('./loss/pack.ru') },
  },
  // gradient-descent
  'gradient-descent': {
    subject: 'ai',
    minutes: 10,
    title: {
      en: 'Gradient descent',
      ru: 'Градиентный спуск',
      de: 'Gradientenabstieg',
      es: 'Descenso de gradiente',
      'pt-BR': 'Descida do gradiente',
    },
    about: {
      en: 'How a machine finds the bottom without seeing it.',
      ru: 'Как машина находит дно, которого не видит.',
      de: 'Wie eine Maschine den tiefsten Punkt findet, ohne ihn zu sehen.',
      es: 'Cómo encuentra una máquina el fondo sin verlo.',
      'pt-BR': 'Como uma máquina encontra o fundo sem enxergá-lo.',
    },
    next: 'neuron',
    load: () => import('./gradient-descent'),
    pack: {
      ru: () => import('./gradient-descent/pack.ru'),
      de: () => import('./gradient-descent/pack.de'),
      es: () => import('./gradient-descent/pack.es'),
      'pt-BR': () => import('./gradient-descent/pack.pt-BR'),
    },
  },
  // neuron
  neuron: {
    subject: 'ai',
    minutes: 10,
    title: { en: 'A neuron', ru: 'Нейрон' },
    about: { en: 'Can one neuron tell these four points apart?', ru: 'Разделит ли один нейрон эти четыре точки?' },
    next: 'backpropagation',
    load: () => import('./neuron'),
    pack: { ru: () => import('./neuron/pack.ru') },
  },
  // backpropagation
  backpropagation: {
    subject: 'ai',
    minutes: 10,
    title: { en: 'Backpropagation', ru: 'Обратное распространение' },
    about: { en: 'A million knobs: how many runs to learn every slope?', ru: 'Миллион ручек: сколько прогонов нужно на все наклоны?' },
    next: 'overfitting',
    load: () => import('./backpropagation'),
    pack: { ru: () => import('./backpropagation/pack.ru') },
  },
  // overfitting
  overfitting: {
    subject: 'ai',
    minutes: 10,
    title: { en: 'Overfitting', ru: 'Переобучение' },
    about: { en: 'Why a model without a single miss can be the worst one.', ru: 'Почему модель без единой ошибки бывает худшей.' },
    next: 'softmax',
    load: () => import('./overfitting'),
    pack: { ru: () => import('./overfitting/pack.ru') },
  },
  // softmax
  softmax: {
    subject: 'ai',
    minutes: 10,
    title: { en: 'Softmax and temperature', ru: 'Softmax и температура' },
    about: { en: 'Every score grows by ten. What happens to the chances?', ru: 'Всем по десять баллов. Что станет с долями?' },
    next: 'embeddings',
    load: () => import('./softmax'),
    pack: { ru: () => import('./softmax/pack.ru') },
  },
  // embeddings
  embeddings: {
    subject: 'ai',
    minutes: 10,
    title: { en: 'Embeddings', ru: 'Эмбеддинги' },
    about: { en: 'How does a program that has seen nothing know which words are close?', ru: 'Откуда программа, не видевшая ничего, знает, какие слова близки?' },
    next: 'attention',
    load: () => import('./embeddings'),
    pack: { ru: () => import('./embeddings/pack.ru') },
  },
  // attention
  attention: {
    subject: 'ai',
    minutes: 10,
    title: { en: 'Attention', ru: 'Внимание' },
    about: { en: 'One word changes, and “it” means something else. How?', ru: 'Заменили одно слово, и «он» значит другое. Как?' },
    next: 'transformer',
    load: () => import('./attention'),
    pack: { ru: () => import('./attention/pack.ru') },
  },
  // transformer
  transformer: {
    subject: 'ai',
    minutes: 10,
    title: { en: 'The transformer', ru: 'Трансформер' },
    about: { en: 'A paragraph, written one piece at a time.', ru: 'Абзац, написанный по кусочку.' },
    load: () => import('./transformer'),
    pack: { ru: () => import('./transformer/pack.ru') },
  },
  // complexity
  complexity: {
    subject: 'computing',
    minutes: 10,
    title: { en: 'How fast is an algorithm', ru: 'Сложность алгоритмов' },
    about: { en: 'Twice the data: how much more work?', ru: 'Данных вдвое больше: насколько больше работы?' },
    next: 'recursion',
    load: () => import('./complexity'),
    pack: { ru: () => import('./complexity/pack.ru') },
  },
  // recursion
  recursion: {
    subject: 'computing',
    minutes: 10,
    title: { en: 'Recursion', ru: 'Рекурсия' },
    about: { en: 'A task that hands a smaller copy of itself on.', ru: 'Задача, которая передаёт дальше свою уменьшенную копию.' },
    next: 'hash-table',
    load: () => import('./recursion'),
    pack: { ru: () => import('./recursion/pack.ru') },
  },
  // hash-table
  'hash-table': {
    subject: 'computing',
    minutes: 10,
    title: { en: 'Hash table', ru: 'Хеш-таблица' },
    about: { en: 'A million names: find one without searching.', ru: 'Миллион имён: как найти нужное, не перебирая?' },
    next: 'graphs',
    load: () => import('./hash-table'),
    pack: { ru: () => import('./hash-table/pack.ru') },
  },
  // graphs
  graphs: {
    subject: 'computing',
    minutes: 10,
    title: { en: 'Graphs', ru: 'Графы' },
    about: { en: 'Seven bridges and a walk nobody could take.', ru: 'Семь мостов и прогулка, которая никому не удалась.' },
    load: () => import('./graphs'),
    pack: { ru: () => import('./graphs/pack.ru') },
  },
} as const satisfies Record<string, LessonEntry>

export type LessonId = keyof typeof LESSONS
export const LESSON_IDS = Object.keys(LESSONS) as LessonId[]

export const isLesson = (id: string | null | undefined): id is LessonId => !!id && Object.hasOwn(LESSONS, id)
export const lessonOf = (id: LessonId): LessonEntry => LESSONS[id]
/** The lesson a pack belongs to. */
export function lessonOfPack(pack: string | null | undefined): LessonId | null {
  const id = pack?.startsWith('atlas.') ? pack.slice(6) : null
  return isLesson(id) ? id : null
}
/** The lesson a thread belongs to: it opens as its page, not as a conversation. */
export function lessonOfThread(thread: string | null | undefined): LessonId | null {
  const id = thread?.startsWith('t-') ? thread.slice(2) : null
  return isLesson(id) ? id : null
}
