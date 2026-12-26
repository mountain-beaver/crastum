// Words on the model. Functions take numbers already written in the language on screen.
import type { PerLanguage } from '../types'

export interface Words {
  pondPlot: string
  racePlot: string
  logPlot: string
  rulerPlot: string
  basePlot: string
  day: string
  dayN: (day: string) => string
  full: string
  all: string
  oneBack: string
  handleDay: string
  doubling: string
  line: (step: string) => string
  stride: string
  days: string
  logOf: (a: string) => string
  doublings: string
  handleAmount: string
  more: (n: string) => string
  times: string
  handleRuler: string
  ratio: string
  baseDial: string
  handlePoint: string
  run: (length: string) => string
  saidPond: (day: string, share: string) => string
  saidHidden: (day: string) => string
  saidRace: (day: string, doubled: string, line: string) => string
  saidLog: (a: string, log: string) => string
  saidRuler: (factor: string) => string
  saidBase: (base: string, ratio: string) => string
}

export const words = {
  en: {
    pondPlot: 'A pond with water lilies, and a line of days below it.',
    racePlot: 'Doubling and a straight line, day by day.',
    logPlot: 'The graph of 2 to the x. A height on the vertical axis gives a number of doublings.',
    rulerPlot: 'Two scales on which every doubling takes the same length. The upper one slides.',
    basePlot: 'A curve b to the x with its tangent.',
    day: 'day',
    dayN: (day) => `day ${day}`,
    full: 'day 30: all covered',
    all: 'all',
    oneBack: 'mark at 1',
    handleDay: 'Day',
    doubling: '× 2 a day',
    line: (step) => `+ ${step} a day`,
    stride: 'the line gains',
    days: 'days',
    logOf: (a) => `log₂ ${a}`,
    doublings: 'doublings',
    handleAmount: 'Number to reach',
    more: (n) => `${n} from 5`,
    times: 'bottom ÷ top',
    handleRuler: 'Upper scale: where its 1 stands',
    ratio: 'slope ÷ height',
    baseDial: 'base',
    handlePoint: 'Point on the curve',
    run: (length) => `${length} back`,
    saidPond: (day, share) => `Day ${day}: covered ${share} of the pond.`,
    saidHidden: (day) => `Day ${day} chosen.`,
    saidRace: (day, doubled, line) => `Day ${day}. Doubling ${doubled}, line ${line}.`,
    saidLog: (a, log) => `Number ${a}: ${log} doublings.`,
    saidRuler: (factor) => `Every number below is ${factor} times the one above.`,
    saidBase: (base, ratio) => `Base ${base}. Slope divided by height ${ratio}.`,
  },
  ru: {
    pondPlot: 'Пруд с кувшинками и ось дней под ним.',
    racePlot: 'Удвоение и прямая день за днём.',
    logPlot: 'График 2 в степени x. Высота на вертикальной оси даёт число удвоений.',
    rulerPlot: 'Две шкалы, где каждое удвоение занимает одну и ту же длину. Верхняя сдвигается.',
    basePlot: 'Кривая b в степени x и её касательная.',
    day: 'день',
    dayN: (day) => `день ${day}`,
    full: 'день 30: закрыт весь',
    all: 'весь',
    oneBack: 'отметка 1',
    handleDay: 'День',
    doubling: '× 2 в день',
    line: (step) => `+ ${step} в день`,
    stride: 'шаг прямой',
    days: 'дни',
    logOf: (a) => `log₂ ${a}`,
    doublings: 'удвоения',
    handleAmount: 'Число, до которого расти',
    more: (n) => `${n} от пяти`,
    times: 'низ : верх',
    handleRuler: 'Верхняя шкала: где стоит её 1',
    ratio: 'наклон : высота',
    baseDial: 'основание',
    handlePoint: 'Точка на кривой',
    run: (length) => `на ${length} левее`,
    saidPond: (day, share) => `День ${day}: закрыто ${share} пруда.`,
    saidHidden: (day) => `Выбран день ${day}.`,
    saidRace: (day, doubled, line) => `День ${day}. Удвоение ${doubled}, прямая ${line}.`,
    saidLog: (a, log) => `Число ${a}: удвоений ${log}.`,
    saidRuler: (factor) => `Каждое число внизу в ${factor} раз больше верхнего.`,
    saidBase: (base, ratio) => `Основание ${base}. Наклон, делённый на высоту, ${ratio}.`,
  },
} satisfies PerLanguage<Words>
