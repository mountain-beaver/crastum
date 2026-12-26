// The built-in model of a topic as the chat sees it: its state for a request (`sceneSnapshot`),
// a checked `scene_update` of a reply shown on it (`applyScene`), and the short name of a state
// for a folded card (`sceneLabel`). The core's parameters are whole numbers in pack units
// (docs/ui-data.md); the explorer keeps the slider value and one shift.
import { content } from '../../../lib/bridge/content'
import type { SceneKind, SceneLens, SceneSnapshot, VisualBlock } from '../../../lib/bridge/chat'
import type { TopicId } from '../../../lib/demo'
import { num, snap } from '../format'
import type { LessonThread } from '../state.svelte'

export type SceneBlock = Extract<VisualBlock, { kind: 'scene_update' }>
export type PlotBlock = Extract<VisualBlock, { kind: 'function_plot' }>
export type SvgBlock = Extract<VisualBlock, { kind: 'svg' }>

/** What the wheel points out besides the current angle. */
export interface ScenePicture {
  lens: SceneLens | null
  start: number | null
  target: number | null
  marks: number[]
}

export const noPicture = (): ScenePicture => ({ lens: null, start: null, target: null, marks: [] })

/** The card in the topic's opening; a message's card is `<message id>:<index of the visual>`. */
export const OPENING = 'opening'

interface Explorer {
  kind: SceneKind
  /** Slider value and shift to the core's parameters, and back (null: not a state it can show). */
  to: (value: number, shift: number) => number[]
  from: (p: number[]) => { value: number; shift: number } | null
}

const one = (kind: SceneKind): Explorer => ({ kind, to: (v) => [v], from: (p) => ({ value: p[0], shift: 0 }) })

const EXPLORERS: Record<TopicId, Explorer> = {
  sine: one('unit_circle'),
  harmonic: one('harmonic'),
  ohm: one('ohm'),
  'binary-search': one('halving'),
  'powers-of-two': one('powers_of_two'),
  // y = (x − h)² + k: the first parameter is twice the factor a, which the explorer keeps at 1.
  parabola: { kind: 'vertex_form', to: (h, k) => [2, h, k], from: (p) => (p[0] === 2 ? { value: p[1], shift: p[2] } : null) },
  // y = mx + b: the first parameter is twice the slope.
  slope: { kind: 'line', to: (m, b) => [Math.round(m * 2), b], from: (p) => ({ value: p[0] / 2, shift: p[1] }) },
}

/** The model on the screen as the learner left it, or null for an own topic. */
export function sceneSnapshot(th: LessonThread): SceneSnapshot | null {
  if (!th.topic) return null
  const r = content.topic(th.topic)?.range
  if (!r) return null
  const e = EXPLORERS[th.topic]
  const values = e.to(snap(th.value, r.step, r.min, r.max), Math.round(th.shift))
  return { kind: e.kind, values, ...(th.topic === 'sine' && th.picture.lens ? { lens: th.picture.lens } : {}) }
}

/** The explorer state a block asks for; null when this topic's model cannot show it. */
export function sceneTarget(topic: TopicId | null, block: SceneBlock): { value: number; shift: number } | null {
  const e = topic ? EXPLORERS[topic] : undefined
  if (!topic || !e || block.scene !== e.kind || !block.params.every(Number.isFinite)) return null
  const at = e.from(block.params)
  const r = content.topic(topic)?.range
  // The host checked the bounds of the core; a stored block may come from a file.
  if (!at || !r || !(at.value >= r.min && at.value <= r.max) || !Number.isFinite(at.shift) || Math.abs(at.shift) > 10) return null
  return at
}

/** Shows a block on the topic's model. False when it cannot be shown (nothing changes). */
export function applyScene(th: LessonThread, block: SceneBlock): boolean {
  const at = sceneTarget(th.topic, block)
  if (!at) return false
  const deg = (v: number | undefined) => (typeof v === 'number' && v >= 0 && v <= 360 ? v : null)
  const pair = th.topic === 'sine'
  th.picture = pair
    ? { lens: block.lens ?? null, start: deg(block.start), target: deg(block.target), marks: block.marks.filter((m) => m >= 0 && m <= 360).slice(0, 8) }
    : noPicture()
  th.value = at.value
  th.shift = at.shift
  return true
}

/** The state of a block in a few characters: `150°`, `h = 2`, `U = 8 V`. */
export function sceneLabel(topic: TopicId, value: number): string {
  const p = content.lesson(topic).scene.param
  return topic === 'sine' ? `${num(value)}${p.unit}` : `${p.symbol} = ${num(value)}${p.unit}`
}
