// Words on the model. Functions take numbers already written in the language on screen.
import type { PerLanguage } from '../types'

export interface Words {
  twelve: string
  search: string
  flattening: string
  repeating: string
  turning: string
  moves: string
  turned: string
  stretched: string
  away: string
  turnDial: string
  zeroed: string
  strong: string
  again: string
  restart: string
  made: (n: number) => string
  tipV: string
  tipStart: string
  angle: (degrees: string) => string
  saidTwelve: (s: { moves: number }) => string
  saidSearch: (s: { angle: string; turned: string; stretch: string | null }) => string
  saidFlat: (s: { lambda: string; det: string; flat: boolean }) => string
  saidRepeat: (s: { from: string; moves: number; away: string }) => string
  saidTurn: (s: { turn: string; keeps: boolean }) => string
}

export const words = {
  en: {
    twelve: 'Twelve arrows pointing all round, moved again and again. Only their directions are shown.',
    search: 'An arrow v that you turn and the arrow Av the move makes of it. Drag the tip of v or use the arrow keys.',
    flattening: 'The plane moved by the matrix A − λE. Change λ with the slider until the plane goes flat.',
    repeating: 'One arrow moved again and again; only its direction is shown. Drag its start or use the arrow keys, then press the button.',
    turning: 'An arrow v and the same arrow after a turn. Set the turn with the slider.',
    moves: 'moves',
    turned: 'Av is turned by',
    stretched: 'λ, the stretch',
    away: 'from the strong line',
    turnDial: 'Turn the plane by',
    zeroed: 'these arrows go to zero',
    strong: 'the strong line',
    again: 'Apply the move',
    restart: 'Start again',
    made: (n) => `moves: ${n}`,
    tipV: 'Tip of arrow v',
    tipStart: 'Start of the repeated arrow',
    angle: (degrees) => `${degrees}°`,
    saidTwelve: ({ moves }) => (moves ? `After ${moves} moves all arrows but two point almost along the line at 45 degrees. Those two stay on the line at 135 degrees.` : 'Twelve arrows point in twelve directions.'),
    saidSearch: ({ angle, turned, stretch }) => (stretch === null ? `v points at ${angle} degrees. Av is turned by ${turned} degrees from it.` : `v points at ${angle} degrees. Av lies on the same line, ${stretch} times v.`),
    saidFlat: ({ lambda, det, flat }) => `λ = ${lambda}, the determinant is ${det}.${flat ? ' The plane is flat.' : ''}`,
    saidRepeat: ({ from, moves, away }) => `Start at ${from} degrees, ${moves} moves. The arrow is ${away} degrees from the strong line.`,
    saidTurn: ({ turn, keeps }) => `A turn by ${turn} degrees. ${keeps ? 'Every arrow keeps its line.' : 'No arrow keeps its line.'}`,
  },
  ru: {
    twelve: 'Двенадцать стрелок во все стороны, их двигают снова и снова. Показаны только направления.',
    search: 'Стрелка v, которую ты крутишь, и стрелка Av, в которую её переводит движение. Тяни конец v или двигай его стрелками клавиатуры.',
    flattening: 'Плоскость после матрицы A − λE. Меняй λ ползунком, пока плоскость не сплющится.',
    repeating: 'Одно и то же движение применяют к стрелке снова и снова, показано только направление. Тяни начальное положение или двигай его стрелками клавиатуры, потом жми кнопку.',
    turning: 'Стрелка v и она же после поворота. Поворот задаётся ползунком.',
    moves: 'ходов',
    turned: 'Av повёрнута на',
    stretched: 'λ, растяжение',
    away: 'до сильной прямой',
    turnDial: 'Поворот плоскости',
    zeroed: 'эти стрелки уходят в ноль',
    strong: 'сильная прямая',
    again: 'Ещё один ход',
    restart: 'Сначала',
    made: (n) => `ходов: ${n}`,
    tipV: 'Конец стрелки v',
    tipStart: 'Начальное положение стрелки',
    angle: (degrees) => `${degrees}°`,
    saidTwelve: ({ moves }) => (moves ? `Ходов: ${moves}. Все стрелки, кроме двух, смотрят почти вдоль прямой под 45 градусов. Эти две остаются на прямой под 135 градусов.` : 'Двенадцать стрелок смотрят в двенадцать сторон.'),
    saidSearch: ({ angle, turned, stretch }) => (stretch === null ? `v смотрит под углом ${angle} градусов. Av отклонена от неё на ${turned} градусов.` : `v смотрит под углом ${angle} градусов. Av лежит на той же прямой и равна v, умноженной на ${stretch}.`),
    saidFlat: ({ lambda, det, flat }) => `λ = ${lambda}, определитель ${det}.${flat ? ' Плоскость сплющена.' : ''}`,
    saidRepeat: ({ from, moves, away }) => `Начало под углом ${from} градусов, ходов: ${moves}. До сильной прямой ${away} градусов.`,
    saidTurn: ({ turn, keeps }) => `Поворот на ${turn} градусов. ${keeps ? 'Каждая стрелка остаётся на своей прямой.' : 'Ни одна стрелка не остаётся на своей прямой.'}`,
  },
} satisfies PerLanguage<Words>
