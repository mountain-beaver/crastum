// Words on the model. Functions take numbers already written in the language on screen.
import type { PerLanguage } from '../types'

export interface Words {
  plot: string
  chart: string
  angle: string
  distance: string
  missAxis: string
  degree: string
  count: string
  onKnown: string
  onNew: string
  onFive: string
  onFresh: string
  metres: (v: string) => string
  showNew: string
  hideNew: string
  exact: string
  smooth: string
  saidCurve: (degree: number, known: string) => string
  saidBoth: (degree: number, known: string, fresh: string) => string
  saidFive: (degree: number, five: string) => string
}

export const words = {
  en: {
    plot: 'Throws of a paper plane: distance by angle, and a curve fitted to some of them.',
    chart: 'Typical miss for every degree of the curve, on known and on new throws.',
    angle: 'angle, °',
    distance: 'distance, m',
    missAxis: 'typical miss, m',
    degree: 'Degree of the curve',
    count: 'Known throws',
    onKnown: 'Miss on known',
    onNew: 'Miss on new',
    onFive: 'Miss on the five',
    onFresh: 'Miss on fresh',
    metres: (v) => `${v} m`,
    showNew: 'Show new throws',
    hideNew: 'Hide new throws',
    exact: 'through every point',
    smooth: 'calmer',
    saidCurve: (d, known) => `Degree ${d}: typical miss on known throws ${known} m.`,
    saidBoth: (d, known, fresh) => `Degree ${d}: miss on known throws ${known} m, on new ones ${fresh} m.`,
    saidFive: (d, five) => `Degree ${d}: typical miss on the five throws ${five} m.`,
  },
  ru: {
    plot: 'Пуски бумажного самолётика: как дальность зависит от угла, и кривая, подобранная по части из них.',
    chart: 'Типичный промах при каждой степени кривой: на известных пусках и на новых.',
    angle: 'угол, °',
    distance: 'дальность, м',
    missAxis: 'типичный промах, м',
    degree: 'Степень кривой',
    count: 'Известных пусков',
    onKnown: 'На известных',
    onNew: 'На новых',
    onFive: 'На этих пяти',
    onFresh: 'На свежих',
    metres: (v) => `${v} м`,
    showNew: 'Пустить ещё 30',
    hideNew: 'Убрать новые',
    exact: 'через все точки',
    smooth: 'спокойнее',
    saidCurve: (d, known) => `Степень ${d}: типичный промах на известных пусках ${known} м.`,
    saidBoth: (d, known, fresh) => `Степень ${d}: промах на известных ${known} м, на новых ${fresh} м.`,
    saidFive: (d, five) => `Степень ${d}: типичный промах на пяти пусках ${five} м.`,
  },
} satisfies PerLanguage<Words>
