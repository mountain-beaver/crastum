// Pure data of the model picker: the options and rows of the configured providers, the
// favourites, where the popover goes and how the effort track answers a key or a pointer.
import type { Effort, ProviderView, TutorConfig } from '../lib/bridge/tutor'
import { CLAUDE_ALIASES, modelName } from '../lib/data/model-name'
import type { ModelStatus } from '../lib/data/tutor.svelte'

/** The status in words: a sign never says it alone. */
export const STATUS_KEY = {
  ready: 'shell.model.status.ready',
  attention: 'shell.model.status.attention',
  signIn: 'shell.model.status.signIn',
  failed: 'shell.model.status.failed',
  local: 'shell.model.status.local',
  checking: 'shell.model.status.checking',
} as const

export interface ModelOption {
  id: string
  label: string
  kind: ProviderView['kind']
  model: string
  status: ModelStatus
  active: boolean
}

/** One option per configured provider: the active one first, the rest sorted by label. */
export function optionsOf(
  config: TutorConfig | null,
  statusOf: (p: ProviderView) => ModelStatus,
): ModelOption[] {
  if (!config) return []
  const activeId = config.slots.cheap ?? config.active
  return config.providers
    .map((p) => ({
      id: p.id,
      label: p.label,
      kind: p.kind,
      model: p.model,
      status: statusOf(p),
      active: p.id === activeId,
    }))
    .sort((a, b) => {
      if (a.active !== b.active) return a.active ? -1 : 1
      return a.label.localeCompare(b.label, 'en', { sensitivity: 'base' })
    })
}

export interface Choice extends ModelOption {
  key: string
  /** The model's name for people; empty: the program or provider picks it. */
  name: string
}

/**
 * One row per model of each provider: its tested list (Claude Code: the family aliases), plus
 * the models it held when the picker opened and the starred ones, so that no row moves or
 * leaves under the pointer and a favourite keeps its number.
 */
export function rowsOf(
  options: ModelOption[],
  catalogues: ReadonlyMap<string, readonly string[]>,
  held: ReadonlyMap<string, string> = new Map(),
  starred: readonly string[] = [],
): Choice[] {
  const stars = starred.map(starOf)
  return options.flatMap((provider) => {
    const list = catalogues.get(provider.id) ?? (provider.kind === 'claude_cli' ? CLAUDE_ALIASES : [])
    const own = stars.flatMap(([id, model]) => (id === provider.id ? [model] : []))
    const kept = [held.get(provider.id), ...own, provider.model].filter((m): m is string => m !== undefined && !list.includes(m))
    return [...new Set([...kept, ...list])].map((model) => ({
      ...provider,
      model,
      key: JSON.stringify([provider.id, model]),
      name: modelName(model),
      active: provider.active && provider.model === model,
    }))
  })
}

/** The provider and model of a stored favourite; anything else names no provider. */
function starOf(key: string): [string, string | undefined] {
  try {
    const [id, model] = JSON.parse(key) as unknown[]
    return typeof id === 'string' && typeof model === 'string' ? [id, model] : ['', undefined]
  } catch {
    return ['', undefined]
  }
}

/** In the order they were starred: a number key keeps pointing at the same model. */
export function favouritesOf(rows: Choice[], starred: readonly string[]): Choice[] {
  return starred.flatMap((key) => rows.find((row) => row.key === key) ?? [])
}

export interface ModelGroup {
  id: string
  label: string
  kind: ProviderView['kind']
  rows: Choice[]
}

/**
 * The rows of one provider, or of every provider that matches the words typed. A model
 * identifier alone is not unique across accounts, so each account keeps its own group.
 */
export function groupsOf(
  rows: Choice[],
  view: string,
  query: string,
  kindLabel: (kind: ModelOption['kind']) => string,
): ModelGroup[] {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean)
  const groups = new Map<string, ModelGroup>()
  for (const row of rows) {
    if (words.length) {
      const text = [row.label, kindLabel(row.kind), row.model, row.name].join(' ').toLowerCase()
      if (!words.every((word) => text.includes(word))) continue
    } else if (row.id !== view) continue
    const group = groups.get(row.id) ?? { id: row.id, label: row.label, kind: row.kind, rows: [] }
    group.rows.push(row)
    groups.set(row.id, group)
  }
  return [...groups.values()]
}

/** Two letters for each provider whose mark another one also has, so the rail tells them apart. */
export function railTags(options: readonly ModelOption[]): Map<string, string> {
  const mark = ({ kind, label }: ModelOption) =>
    kind === 'anthropic' || kind === 'claude_cli' ? 'claude'
    : kind === 'codex_cli' || kind === 'custom_cli' ? 'code'
    : kind === 'gemini_cli' || kind === 'opencode_cli' || kind === 'ollama' ? kind
    : `letter ${Array.from(label.trim())[0]}`
  const shared = options.filter((a) => options.some((b) => b !== a && mark(a) === mark(b)))
  return new Map(
    shared.map((o) => {
      const [first = '', second] = o.label.trim().split(/\s+/)
      const letters = second ? [Array.from(first)[0], Array.from(second)[0]] : Array.from(first).slice(0, 2)
      return [o.id, letters.join('').toUpperCase()]
    }),
  )
}

export function favouriteKeys(value: unknown): string[] {
  return Array.isArray(value) ? [...new Set(value.filter((key): key is string => typeof key === 'string'))] : []
}

/** 1 to 9 of a digit key, whatever the layout puts on it; else 0. */
export function digitOf(code: string): number {
  return Number(/^(?:Digit|Numpad)([1-9])$/.exec(code)?.[1] ?? 0)
}

/** The step of a track of `count` equal steps under the pointer. */
export function stepAt(x: number, left: number, width: number, count: number): number {
  return Math.max(0, Math.min(count - 1, Math.floor(((x - left) / width) * count)))
}

/** The step a key asks for, or null. The ends do not wrap: it is a scale, not a ring. */
export function stepByKey(key: string, current: number, count: number): number | null {
  if (key === 'Home') return 0
  if (key === 'End') return count - 1
  const by = key === 'ArrowRight' || key === 'ArrowUp' ? 1 : key === 'ArrowLeft' || key === 'ArrowDown' ? -1 : 0
  if (!by) return null
  return current < 0 ? 0 : Math.max(0, Math.min(count - 1, current + by))
}

export const EFFORT_KEYS = {
  low: ['shell.model.effort.low', 'shell.model.effort.lowHint'],
  medium: ['shell.model.effort.medium', 'shell.model.effort.mediumHint'],
  high: ['shell.model.effort.high', 'shell.model.effort.highHint'],
  xhigh: ['shell.model.effort.xhigh', 'shell.model.effort.xhighHint'],
  max: ['shell.model.effort.max', 'shell.model.effort.maxHint'],
} as const satisfies Record<Effort, readonly [string, string]>

/** What stands under "Default": the level that is used, the provider's own, or nothing while it is not known. */
export function defaultHintOf(level: Effort | null | undefined) {
  if (level === undefined) return null
  return level ? EFFORT_KEYS[level][1] : 'shell.model.effort.defaultHint'
}

/** The level to show: only one the model accepts. */
export function effortOf(p: Pick<ProviderView, 'effort' | 'efforts'> | undefined): Effort | null {
  return p?.effort && p.efforts?.includes(p.effort) ? p.effort : null
}

export interface Box {
  left: number
  right: number
  top: number
  bottom: number
}

export interface Place {
  left: number
  /** Set when the popover stands above its trigger (distance from the bottom of the window). */
  bottom: number | null
  top: number | null
  height: number
  origin: string
}

const GAP = 8
const EDGE = 8
/** Under this height beside the trigger the popover lies over it instead. */
const LEAST = 340

/** Where a popover of this size opens from its trigger: the side with room, inside the window. */
export function placePopover(anchor: Box, view: { width: number; height: number }, size: { width: number; height: number }): Place {
  const above = anchor.top - GAP - EDGE
  const below = view.height - anchor.bottom - GAP - EDGE
  const up = above >= size.height || above >= below
  const room = up ? above : below
  const over = room < Math.min(LEAST, size.height)
  const height = Math.min(size.height, over ? view.height - 2 * EDGE : room)
  // A trigger on the right half opens to the left.
  const end = anchor.left + anchor.right > view.width
  const left = Math.max(EDGE, Math.min(end ? anchor.right - size.width : anchor.left, view.width - EDGE - size.width))
  return {
    left,
    bottom: over ? EDGE : up ? view.height - anchor.top + GAP : null,
    top: over || up ? null : anchor.bottom + GAP,
    height,
    origin: `${up ? 'bottom' : 'top'} ${end ? 'right' : 'left'}`,
  }
}
