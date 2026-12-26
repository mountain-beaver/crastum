// Words on the model. Functions take numbers already written in the language on screen.
import type { PerLanguage } from '../types'

export interface Words {
  river: string
  steps: string
  aiming: string
  scaling: string
  comparing: string
  time: string
  seconds: (t: string) => string
  width: string
  stillWater: string
  withWater: string
  engine: string
  water: string
  across: string
  flag: string
  shadow: string
  own: string
  tipOwn: string
  tipEngine: string
  tipStretch: string
  tipOther: string
  saidRiver: (s: { t: string; drift: string; up: string }) => string
  saidStill: string
  saidOwn: (s: { b: string }) => string
  saidSum: (s: { a: string; total: string }) => string
  saidScale: (s: { k: string; end: string }) => string
  saidDot: (s: { b: string; n: string }) => string
}

export const words = {
  en: {
    river: 'A river seen from above, with a boat that crosses it and a second boat in still water.',
    steps: 'A plane with arrow a and an arrow b of your own. Drag the tip of b or use the arrow keys.',
    aiming: 'The arrows of the engine and of the current, added. Drag the tip of the engine arrow or use the arrow keys.',
    scaling: 'From the end of arrow b, a number of arrows a lead towards the flag. Drag the tip or use the arrow keys.',
    comparing: 'Arrow a, arrow b of your own and the part of b that lies along a. Drag the tip of b or use the arrow keys.',
    time: 'time',
    seconds: (t) => `${t} s`,
    width: '20 m',
    stillWater: 'still water',
    withWater: 'river',
    engine: 'engine a',
    water: 'current b',
    across: 'straight across',
    flag: 'flag',
    shadow: 'part along a',
    own: 'b',
    tipOwn: 'Tip of your arrow',
    tipEngine: 'Tip of the engine arrow',
    tipStretch: 'Tip of the stretched arrow',
    tipOther: 'Tip of arrow b',
    saidRiver: ({ t, drift, up }) => `After ${t} seconds the boat in the river is ${drift} metres downstream and ${up} metres across. The boat in still water is ${up} metres across.`,
    saidStill: 'The boat stands at the near bank. The engine points straight across, the current to the right.',
    saidOwn: ({ b }) => `Arrow a is (3, 2). Your arrow b is ${b}.`,
    saidSum: ({ a, total }) => `Engine a = ${a}, current b = (3, 0), together ${total}.`,
    saidScale: ({ k, end }) => `k = ${k}. You arrive at ${end}; the flag is at (1, −4).`,
    saidDot: ({ b, n }) => `a = (4, 2), b = ${b}. Their dot product is ${n}.`,
  },
  ru: {
    river: 'Река сверху: лодка переплывает её, а вторая такая же идёт в стоячей воде.',
    steps: 'Плоскость со стрелкой a и твоей стрелкой b. Тяни конец b или двигай его стрелками клавиатуры.',
    aiming: 'Стрелки мотора и течения, сложенные вместе. Тяни конец стрелки мотора или двигай его стрелками клавиатуры.',
    scaling: 'От конца стрелки b несколько стрелок a ведут к флажку. Тяни конец или двигай его стрелками клавиатуры.',
    comparing: 'Стрелка a, твоя стрелка b и та часть b, что лежит вдоль a. Тяни конец b или двигай его стрелками клавиатуры.',
    time: 'время',
    seconds: (t) => `${t} с`,
    width: '20 м',
    stillWater: 'стоячая вода',
    withWater: 'река',
    engine: 'мотор a',
    water: 'течение b',
    across: 'ровно поперёк',
    flag: 'флажок',
    shadow: 'часть вдоль a',
    own: 'b',
    tipOwn: 'Конец твоей стрелки',
    tipEngine: 'Конец стрелки мотора',
    tipStretch: 'Конец растянутой стрелки',
    tipOther: 'Конец стрелки b',
    saidRiver: ({ t, drift, up }) => `Время ${t} с. Лодку в реке снесло на ${drift} м, поперёк она прошла ${up} м. Лодка в стоячей воде прошла поперёк ${up} м.`,
    saidStill: 'Лодка у своего берега. Мотор направлен поперёк реки, течение вправо.',
    saidOwn: ({ b }) => `Стрелка a равна (3; 2). Твоя стрелка b равна ${b}.`,
    saidSum: ({ a, total }) => `Мотор a = ${a}, течение b = (3; 0), вместе ${total}.`,
    saidScale: ({ k, end }) => `k = ${k}. Ты приходишь в точку ${end}, флажок в точке (1; −4).`,
    saidDot: ({ b, n }) => `a = (4; 2), b = ${b}. Скалярное произведение равно ${n}.`,
  },
} satisfies PerLanguage<Words>
