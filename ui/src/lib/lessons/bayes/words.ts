// Words on the model. Functions take numbers already written in the language on screen.
import type { PerLanguage } from '../types'

export interface Words {
  picture: string
  everyone: (n: string) => string
  positive: (n: string) => string
  negative: (n: string) => string
  twice: (n: string) => string
  once: (n: string) => string
  have: (n: string) => string
  alarms: (n: string) => string
  missed: (n: string) => string
  real: string
  realTwice: string
  finds: string
  test: string
  gather: string
  retest: string
  undo: string
  baseGroup: string
  rare: string
  miss: string
  alarm: string
  percent: (n: string) => string
  saidCrowd: (rare: string) => string
  saidTested: (positive: string, have: string, alarms: string, share: string) => string
  saidTwice: (positive: string, have: string, alarms: string, share: string) => string
  saidBoth: (finds: string, share: string) => string
}

export const words = {
  en: {
    picture: 'A thousand people as dots. After a test the positive ones stand apart from the rest.',
    everyone: (n) => `${n} people`,
    positive: (n) => `Positive: ${n}`,
    negative: (n) => `Negative: ${n}`,
    twice: (n) => `Positive twice: ${n}`,
    once: (n) => `Then negative: ${n}`,
    have: (n) => `have it ${n}`,
    alarms: (n) => `false alarms ${n}`,
    missed: (n) => `missed ${n}`,
    real: 'Positive: has it',
    realTwice: 'Twice: has it',
    finds: 'Test finds it',
    test: 'Test everyone',
    gather: 'Gather back',
    retest: 'Test them again',
    undo: 'Undo the second',
    baseGroup: 'Which share: pick one to see its group',
    rare: 'Have it',
    miss: 'Missed',
    alarm: 'Alarms',
    percent: (n) => `${n}%`,
    saidCrowd: (rare) => `A thousand people, ${rare} of them have it. Nobody is tested yet.`,
    saidTested: (positive, have, alarms, share) => `Positive: ${positive}, of them have it ${have}, false alarms ${alarms}. Of the positive, the share who have it is ${share}.`,
    saidTwice: (positive, have, alarms, share) => `Positive twice: ${positive}, of them have it ${have}, false alarms ${alarms}. Chance ${share}.`,
    saidBoth: (finds, share) => `Share found among those who have it: ${finds}. Share who have it among the positive: ${share}.`,
  },
  ru: {
    picture: 'Тысяча человек точками. После теста те, у кого он сработал, стоят отдельно от остальных.',
    everyone: (n) => `${n} человек`,
    positive: (n) => `Сработал: ${n}`,
    negative: (n) => `Молчит: ${n}`,
    twice: (n) => `Дважды сработал: ${n}`,
    once: (n) => `Второй молчит: ${n}`,
    have: (n) => `больны ${n}`,
    alarms: (n) => `тревог зря ${n}`,
    missed: (n) => `пропущено ${n}`,
    real: 'Болен, если «да»',
    realTwice: 'Болен, два «да»',
    finds: 'Тест находит',
    test: 'Проверить всех',
    gather: 'Собрать всех',
    retest: 'Проверить их снова',
    undo: 'Отменить второй',
    baseGroup: 'Две доли: выбери одну, чтобы увидеть её группу',
    rare: 'Больных',
    miss: 'Пропуски',
    alarm: 'Тревоги',
    percent: (n) => `${n}%`,
    saidCrowd: (rare) => `Тысяча человек, больных среди них ${rare}. Пока никого не проверяли.`,
    saidTested: (positive, have, alarms, share) => `Тест сработал у ${positive}: больных ${have}, ложных тревог ${alarms}. Вероятность болезни ${share}.`,
    saidTwice: (positive, have, alarms, share) => `Дважды сработал у ${positive}: больных ${have}, ложных тревог ${alarms}. Вероятность болезни ${share}.`,
    saidBoth: (finds, share) => `Доля найденных среди больных ${finds}. Доля больных среди тех, у кого тест сработал, ${share}.`,
  },
} satisfies PerLanguage<Words>
