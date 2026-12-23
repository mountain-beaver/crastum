// The seven reference topics (reference/prototype/atlas.js lessons table, D-08).
// Owned by the lesson agent from D2 on. Each topic also has a scene (TopicLesson below): the
// slider, the readout, the plot frame and the sample tables the canvas draws from.
import type { SceneRow, SceneSpec, SceneState, ScenePoint, Topic, TopicId, TopicLesson } from './types'

export const topics: Topic[] = [
  {
    id: 'sine',
    subject: 'math',
    title: 'Sine and the unit circle',
    ask: 'Why does sine look like a wave?',
    explain:
      'The point’s **height** is the sine of its angle. Trace that height as the point moves around the circle and you get a wave.',
    sceneTitle: 'The unit circle',
    range: { min: 0, max: 360, step: 1, start: 55 },
  },
  {
    id: 'parabola',
    subject: 'math',
    title: 'Shifting a parabola',
    ask: 'How do I move a parabola to the right?',
    explain: 'Change **h** in y = (x − h)². The vertex is where the expression inside the parentheses equals zero.',
    sceneTitle: 'Horizontal shift',
    range: { min: -3, max: 3, step: 1, start: -1 },
  },
  {
    id: 'slope',
    subject: 'math',
    title: 'Slope of a line',
    ask: 'What determines how steep a line is?',
    explain: 'The slope **m** tells you how much y changes when x increases by one.',
    sceneTitle: 'The line y = mx',
    range: { min: -3, max: 3, step: 0.5, start: 1 },
  },
  {
    id: 'harmonic',
    subject: 'physics',
    title: 'Harmonic motion',
    ask: 'How does displacement change during an oscillation?',
    explain:
      'One turn represents one period. The height of the point gives the **displacement** as a fraction of the amplitude.',
    sceneTitle: 'Phase and displacement',
    range: { min: 0, max: 360, step: 1, start: 35 },
  },
  {
    id: 'ohm',
    subject: 'physics',
    title: 'Ohm’s law',
    ask: 'How are voltage and current related?',
    explain: 'With resistance fixed at 4 Ω, doubling the voltage doubles the current.',
    sceneTitle: 'Current · I = U / 4',
    range: { min: 0, max: 16, step: 1, start: 8 },
  },
  {
    id: 'binary-search',
    subject: 'cs',
    title: 'Binary search',
    ask: 'Why is binary search so fast?',
    explain: 'Each step cuts the search space roughly in half. Start with 64 items and see how many remain.',
    sceneTitle: 'Search space',
    range: { min: 0, max: 6, step: 1, start: 2 },
  },
  {
    id: 'powers-of-two',
    subject: 'cs',
    title: 'Powers of two',
    ask: 'How quickly do binary combinations grow?',
    explain: 'Each extra bit doubles the number of possible combinations.',
    sceneTitle: 'Combinations · 2^n',
    range: { min: 0, max: 6, step: 1, start: 3 },
  },
]

export function topicById(id: string): Topic | undefined {
  return topics.find((t) => t.id === id)
}

// ---------------------------------------------------------------- scenes (sample tables)

/** How a scene turns the slider value into numbers. Pure; stage 01 moves this into the core. */
interface SceneModel {
  /** Curve height at input x for slider value v. */
  f: (v: number, x: number, s: number) => number
  /** Highlighted point for slider value v. */
  point: (v: number, s: number) => ScenePoint
  /** Readout value for slider value v. */
  output: (v: number, s: number) => number
  /** Table values (after the input column) at input x. */
  values: (v: number, x: number, s: number) => number[]
}

const rad = (deg: number) => (deg * Math.PI) / 180
const range = (from: number, to: number, step = 1) =>
  Array.from({ length: Math.round((to - from) / step) + 1 }, (_, i) => from + i * step)

const SINE: SceneModel = {
  f: (_v, x) => Math.sin(rad(x)),
  point: (v) => ({ x: v, y: Math.sin(rad(v)) }),
  output: (v) => Math.sin(rad(v)),
  values: (_v, x) => [Math.cos(rad(x)), Math.sin(rad(x))],
}

const MODELS: Record<TopicId, SceneModel> = {
  sine: SINE,
  harmonic: { ...SINE, values: (_v, x) => [Math.sin(rad(x))] },
  parabola: {
    f: (h, x, k) => (x - h) ** 2 + k,
    point: (h, k) => ({ x: h, y: k }),
    output: (h) => h,
    values: (h, x, k) => [(x - h) ** 2 + k],
  },
  slope: {
    f: (m, x, b) => m * x + b,
    point: (m, b) => ({ x: 2, y: 2 * m + b }),
    output: (m, b) => 2 * m + b,
    values: (m, x, b) => [m * x + b],
  },
  ohm: {
    f: (_u, x) => x / 4,
    point: (u) => ({ x: u, y: u / 4 }),
    output: (u) => u / 4,
    values: (_u, x) => [x / 4],
  },
  'binary-search': {
    f: (_n, x) => 64 / 2 ** x,
    point: (n) => ({ x: n, y: 64 / 2 ** n }),
    output: (n) => 64 / 2 ** n,
    values: (_n, x) => [64 / 2 ** x],
  },
  'powers-of-two': {
    f: (_n, x) => 2 ** x,
    point: (n) => ({ x: n, y: 2 ** n }),
    output: (n) => 2 ** n,
    values: (_n, x) => [2 ** x],
  },
}

const WAVE_INPUTS = [0, 30, 45, 60, 90, 120, 150, 180, 210, 240, 270, 300, 330, 360]

export const lessons: Record<TopicId, TopicLesson> = {
  sine: {
    scene: {
      kind: 'circle',
      param: { symbol: 'θ', unit: '°', name: 'Angle in degrees' },
      output: { symbol: 'sin θ', unit: '', form: 'number' },
      discrete: false,
      x: { min: 0, max: 360, ticks: [0, 90, 180, 270, 360] },
      y: { min: -1, max: 1, ticks: [-1, 0, 1] },
      xUnit: '°',
      axisNames: { x: 'θ', y: 'sin θ' },
      table: { columns: ['θ (°)', 'cos θ', 'sin θ'], inputs: WAVE_INPUTS },
    },
  },
  parabola: {
    scene: {
      kind: 'graph',
      param: { symbol: 'h', unit: '', name: 'Horizontal shift h' },
      output: { symbol: 'V', unit: '', form: 'point' },
      discrete: false,
      x: { min: -5, max: 5, ticks: [-4, -2, 0, 2, 4] },
      y: { min: -3, max: 9, ticks: [-2, 0, 2, 4, 6, 8] },
      xUnit: '',
      axisNames: { x: 'x', y: 'y' },
      table: { columns: ['x', 'y = (x − h)² + k'], inputs: range(-3, 3) },
    },
  },
  slope: {
    scene: {
      kind: 'graph',
      param: { symbol: 'm', unit: '', name: 'Slope m' },
      output: { symbol: 'y(2)', unit: '', form: 'number' },
      discrete: false,
      x: { min: -3, max: 3, ticks: range(-3, 3) },
      y: { min: -9, max: 9, ticks: [-9, -6, -3, 0, 3, 6, 9] },
      xUnit: '',
      axisNames: { x: 'x', y: 'y' },
      table: { columns: ['x', 'y = mx + b'], inputs: range(-3, 3) },
    },
  },
  harmonic: {
    scene: {
      kind: 'circle',
      param: { symbol: 'φ', unit: '°', name: 'Phase in degrees' },
      output: { symbol: 'x/A', unit: '', form: 'number' },
      discrete: false,
      x: { min: 0, max: 360, ticks: [0, 90, 180, 270, 360] },
      y: { min: -1, max: 1, ticks: [-1, 0, 1] },
      xUnit: '°',
      axisNames: { x: 'φ', y: 'x/A' },
      table: { columns: ['φ (°)', 'x/A'], inputs: range(0, 360, 45) },
    },
  },
  ohm: {
    scene: {
      kind: 'graph',
      param: { symbol: 'U', unit: ' V', name: 'Voltage in volts' },
      output: { symbol: 'I', unit: ' A', form: 'number' },
      discrete: false,
      x: { min: 0, max: 16, ticks: [0, 4, 8, 12, 16] },
      y: { min: 0, max: 4, ticks: [0, 1, 2, 3, 4] },
      xUnit: '',
      axisNames: { x: 'U (V)', y: 'I (A)' },
      table: { columns: ['U (V)', 'I (A)'], inputs: [0, 4, 8, 12, 16] },
    },
  },
  'binary-search': {
    scene: {
      kind: 'graph',
      param: { symbol: 'n', unit: '', name: 'Halving steps' },
      output: { symbol: 'N', unit: '', form: 'number' },
      discrete: true,
      x: { min: 0, max: 6, ticks: range(0, 6) },
      y: { min: 0, max: 64, ticks: [0, 16, 32, 48, 64] },
      xUnit: '',
      axisNames: { x: 'steps n', y: 'items N' },
      table: { columns: ['n', 'N = 64 / 2^n'], inputs: range(0, 6) },
    },
  },
  'powers-of-two': {
    scene: {
      kind: 'graph',
      param: { symbol: 'n', unit: '', name: 'Number of bits' },
      output: { symbol: 'N', unit: '', form: 'number' },
      discrete: true,
      x: { min: 0, max: 6, ticks: range(0, 6) },
      y: { min: 0, max: 64, ticks: [0, 16, 32, 48, 64] },
      xUnit: '',
      axisNames: { x: 'bits n', y: 'combinations N' },
      table: { columns: ['n', 'N = 2^n'], inputs: range(0, 6) },
    },
  },
}

const CURVE_SAMPLES = 720
const near = (a: number, b: number) => Math.abs(a - b) < 1e-9

/** The scene of topic `id` at slider value `v`: point, readout, curve samples and table rows. */
export function sceneState(id: TopicId, v: number, shift = 0): SceneState {
  const spec: SceneSpec = lessons[id].scene
  const m = MODELS[id]
  const point = m.point(v, shift)
  const xs = spec.discrete
    ? range(spec.x.min, spec.x.max)
    : range(0, CURVE_SAMPLES).map((i) => spec.x.min + ((spec.x.max - spec.x.min) * i) / CURVE_SAMPLES)
  const curve = xs.map((x) => ({ x, y: m.f(v, x, shift) }))
  const inputs = [...spec.table.inputs]
  if (!inputs.some((x) => near(x, point.x))) inputs.push(point.x)
  inputs.sort((a, b) => a - b)
  const rows: SceneRow[] = inputs.map((x) => ({ input: x, values: m.values(v, x, shift), current: near(x, point.x) }))
  return { value: v, output: m.output(v, shift), point, curve, rows }
}
