// Words on the model and spoken for it. Numbers come in as written for the language on screen.
import type { PerLanguage } from '../types'

export interface Words {
  cityLabel: string
  drawLabel: string
  netLabel: string
  roadsLabel: string
  crossed: string
  lines: string
  oddPoints: string
  stepsTo: (point: string) => string
  taken: string
  minutes: string
  of: (a: number, b: number) => string
  unknown: string
  queue: string
  stack: string
  marks: (on: boolean) => string
  takenList: (points: string) => string
  noneHere: string
  emptyList: string
  list: (kind: string, points: string) => string
  path: (points: string) => string
  walkStart: string
  walkOn: (from: string) => string
  walkStuck: (crossed: number, all: number) => string
  walkDone: string
  noBridge: string
  drawHint: string
  drawMore: (point: string) => string
  drawDone: string
  tooMany: string
  buildHint: string
  linkHint: string
  linkMore: (point: string) => string
  notNext: (kind: string) => string
  takeHint: string
  circles: (point: string) => string
  allTaken: string
  wayHint: string
  noRoad: string
  wayDone: (time: number) => string
  restart: string
  clear: string
  build: string
  restore: string
  step: string
  runAll: string
  point: (name: string, degree: number) => string
  place: (name: string) => string
  saidLinks: (links: string) => string
  noLinks: string
}

export const words = {
  en: {
    cityLabel: 'The city of the seven bridges. Tap a part of the land, then a neighbouring one, to walk over a bridge.',
    drawLabel: 'The city and its bridges. Tap two points to draw a line between them.',
    netLabel: 'Points and the lines between them.',
    roadsLabel: 'Roads between points, each with its minutes.',
    crossed: 'bridges crossed',
    lines: 'lines drawn',
    oddPoints: 'points of odd degree',
    stepsTo: (point) => `steps to ${point}`,
    taken: 'points taken',
    minutes: 'minutes on the way',
    of: (a, b) => `${a} of ${b}`,
    unknown: '?',
    queue: 'Queue',
    stack: 'Stack',
    marks: (on) => (on ? 'Marks: on' : 'Marks: off'),
    takenList: (points) => `taken: ${points}`,
    noneHere: 'No bridge joins these two pieces of land.',
    emptyList: 'empty',
    list: (kind, points) => `${kind}: ${points}`,
    path: (points) => `way: ${points}`,
    walkStart: 'Tap a point to start the walk there.',
    walkOn: (from) => `You are at ${from}. Tap the other end of a free bridge.`,
    walkStuck: (crossed, all) => `Dead end. Crossed ${crossed} of ${all}.`,
    walkDone: 'Every bridge crossed exactly once.',
    noBridge: 'No free bridge leads there from here.',
    drawHint: 'Tap two points: one line for each bridge between those lands.',
    drawMore: (point) => `From ${point} to which point?`,
    drawDone: 'The whole city is drawn.',
    tooMany: 'There are fewer bridges between these two. Their lines are gone.',
    buildHint: 'Tap two points to add a bridge. The same pair again clears its bridges.',
    linkHint: 'Tap two points to add or remove a link.',
    linkMore: (point) => `From ${point} to which point?`,
    notNext: (kind) => (kind === 'queue' ? 'A queue gives the point that has waited longest.' : 'A stack gives the point put in last, at the end of the list.'),
    takeHint: 'Tap the point that is taken next.',
    circles: (point) => `${point} taken again: without marks the search goes round in circles.`,
    allTaken: 'Every point has been taken.',
    wayHint: 'Tap neighbouring points, one by one, from A to F.',
    noRoad: 'No road joins these two.',
    wayDone: (time) => `You are at F. Minutes: ${time}.`,
    restart: 'Start again',
    clear: 'Clear',
    build: 'Build',
    restore: 'As it was',
    step: 'Step',
    runAll: 'To the end',
    point: (name, degree) => `Point ${name}, degree ${degree}`,
    place: (name) => `Point ${name}`,
    saidLinks: (links) => `Links: ${links}.`,
    noLinks: 'No lines yet.',
  },
  ru: {
    cityLabel: 'Город семи мостов. Нажми на часть суши, потом на соседнюю, чтобы перейти по мосту.',
    drawLabel: 'Город и его мосты. Нажми две точки, чтобы провести между ними линию.',
    netLabel: 'Точки и линии между ними.',
    roadsLabel: 'Дороги между точками, у каждой свои минуты.',
    crossed: 'мостов пройдено',
    lines: 'линий проведено',
    oddPoints: 'нечётных точек',
    stepsTo: (point) => `шагов до ${point}`,
    taken: 'точек взято',
    minutes: 'минут в пути',
    of: (a, b) => `${a} из ${b}`,
    unknown: '?',
    queue: 'Очередь',
    stack: 'Стопка',
    marks: (on) => (on ? 'Метки: да' : 'Метки: нет'),
    takenList: (points) => `взяты: ${points}`,
    noneHere: 'Между этими частями суши моста нет.',
    emptyList: 'пусто',
    list: (kind, points) => `${kind}: ${points}`,
    path: (points) => `путь: ${points}`,
    walkStart: 'Нажми на точку, с которой начнёшь прогулку.',
    walkOn: (from) => `Ты в ${from}. Нажми на другой конец свободного моста.`,
    walkStuck: (crossed, all) => `Тупик. Пройдено ${crossed} из ${all}.`,
    walkDone: 'Все мосты пройдены ровно по разу.',
    noBridge: 'Отсюда туда нет свободного моста.',
    drawHint: 'Нажми две точки, чтобы провести линию. Линий столько, сколько мостов.',
    drawMore: (point) => `Из ${point} в какую точку?`,
    drawDone: 'Весь город нарисован.',
    tooMany: 'Между этими двумя мостов меньше. Их линии стёрты.',
    buildHint: 'Нажми две точки: добавится мост. Та же пара ещё раз уберёт её мосты.',
    linkHint: 'Нажми две точки, чтобы провести или стереть связь.',
    linkMore: (point) => `Из ${point} в какую точку?`,
    notNext: (kind) => (kind === 'queue' ? 'Очередь отдаёт ту точку, что ждёт дольше всех.' : 'Стопка отдаёт ту точку, что положена последней, в конце списка.'),
    takeHint: 'Нажми на точку, которая берётся следующей.',
    circles: (point) => `${point} взята ещё раз: без меток обход ходит по кругу.`,
    allTaken: 'Все точки взяты.',
    wayHint: 'Нажимай соседние точки по одной, от A до F.',
    noRoad: 'Между этими двумя дороги нет.',
    wayDone: (time) => `Ты в F. Минут: ${time}.`,
    restart: 'Сначала',
    clear: 'Стереть',
    build: 'Строить',
    restore: 'Как было',
    step: 'Шаг',
    runAll: 'До конца',
    point: (name, degree) => `Точка ${name}, степень ${degree}`,
    place: (name) => `Точка ${name}`,
    saidLinks: (links) => `Связи: ${links}.`,
    noLinks: 'Линий пока нет.',
  },
} satisfies PerLanguage<Words>
