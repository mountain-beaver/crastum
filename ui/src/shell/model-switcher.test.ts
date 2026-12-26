import { describe, expect, it } from 'vitest'
import type { KindInfo, ProviderView, TutorConfig } from '../lib/bridge/tutor'
import type { ModelStatus } from '../lib/data/tutor.svelte'
import { defaultHintOf, digitOf, effortOf, favouriteKeys, favouritesOf, groupsOf, optionsOf, placePopover, railTags, rowsOf, stepAt, stepByKey } from './model-switcher'

const KEY_KIND: KindInfo = { kind: 'anthropic', offered: true, needs_key: true, default_endpoint: 'https://api.anthropic.com' }
const LOCAL_KIND: KindInfo = { kind: 'ollama', offered: true, needs_key: false, default_endpoint: 'http://localhost:11434' }

function provider(id: string, label: string, patch: Partial<ProviderView> = {}): ProviderView {
  return {
    id,
    kind: 'anthropic',
    label,
    endpoint: 'https://api.anthropic.com',
    model: 'claude-sonnet',
    needs_key: true,
    has_key: true,
    key_persistent: false,
    ...patch,
  }
}

function config(providers: ProviderView[], active: string | null = null, kinds: KindInfo[] = [KEY_KIND, LOCAL_KIND]): TutorConfig {
  return {
    providers,
    slots: { strong: null, cheap: active, vision: null },
    active,
    keyring: { available: false, enabled: false },
    kinds,
    price_table_date: '2026-01-01',
  }
}

const statusOf = (kinds: KindInfo[]) => (p: ProviderView): ModelStatus => {
  const kind = kinds.find((k) => k.kind === p.kind)
  return kind?.needs_key && !p.has_key ? 'attention' : 'ready'
}

describe('optionsOf', () => {
  it('returns no rows without a config', () => {
    expect(optionsOf(null, () => 'local')).toEqual([])
  })

  it('returns no rows without providers', () => {
    expect(optionsOf(config([]), statusOf([KEY_KIND]))).toEqual([])
  })

  it('marks a provider without a key as attention and maps every field', () => {
    const kinds = [KEY_KIND, LOCAL_KIND]
    const cfg = config(
      [
        provider('a', 'No key', { has_key: false, model: '' }),
        provider('b', 'Key set'),
        provider('c', 'Ollama', { kind: 'ollama', has_key: false, model: 'llama3' }),
      ],
      'b',
      kinds,
    )
    const rows = optionsOf(cfg, statusOf(kinds))
    const byId = Object.fromEntries(rows.map((r) => [r.id, r]))
    expect(byId.a).toEqual({ id: 'a', label: 'No key', kind: 'anthropic', model: '', status: 'attention', active: false })
    expect(byId.b.status).toBe('ready')
    expect(byId.b.active).toBe(true)
    expect(byId.c.status).toBe('ready')
  })

  it('puts the active provider first, then sorts the rest by label', () => {
    const cfg = config(
      [provider('g', 'Gemini'), provider('z', 'Claude'), provider('a', 'Anthropic')],
      'z',
    )
    const rows = optionsOf(cfg, statusOf([KEY_KIND]))
    expect(rows.map((r) => r.label)).toEqual(['Claude', 'Anthropic', 'Gemini'])
    expect(rows.map((r) => r.active)).toEqual([true, false, false])
  })

  it('sorts by label when no provider is active', () => {
    const cfg = config([provider('g', 'Gemini'), provider('a', 'Anthropic')], null)
    expect(optionsOf(cfg, statusOf([KEY_KIND])).map((r) => r.label)).toEqual(['Anthropic', 'Gemini'])
  })
})

describe('rows and groups', () => {
  const options = optionsOf(config([provider('a', 'Home'), provider('b', 'Work')], 'a'), statusOf([KEY_KIND]))
  const models = new Map([['a', [...Array.from({ length: 200 }, (_, i) => 'version-' + i), 'version-1', 'claude-sonnet']]])
  const rows = rowsOf(options, models)
  const star = JSON.stringify(['a', 'claude-sonnet'])
  const ids = (list: { model: string }[]) => list.map((r) => r.model)

  it('distinguishes accounts and keeps one active row in a large catalogue', () => {
    expect(rows.filter((r) => r.id === 'a')).toHaveLength(201)
    expect(rows.filter((r) => r.id === 'b')).toHaveLength(1)
    expect(rows.filter((r) => r.active).map((r) => r.key)).toEqual([star])
  })

  it('shows one provider, or every match of the words across providers', () => {
    expect(groupsOf(rows, 'b', '  ', String).map((g) => g.id)).toEqual(['b'])
    expect(ids(groupsOf(rows, 'b', '  ANTHROPIC  199 home ', String).flatMap((g) => g.rows))).toEqual(['version-199'])
    expect(groupsOf(rows, 'a', 'missing', String)).toEqual([])
  })

  it('keeps the favourites in the order they were starred', () => {
    const other = JSON.stringify(['b', 'claude-sonnet'])
    expect(favouritesOf(rows, [other, 'gone', star]).map((r) => r.id)).toEqual(['b', 'a'])
  })

  it('offers the family aliases of Claude Code and keeps the model held at opening', () => {
    const cli = (model: string) => optionsOf(config([provider('c', 'Claude Code', { kind: 'claude_cli', model })], 'c'), statusOf([KEY_KIND]))
    expect(ids(rowsOf(cli(''), new Map()))).toEqual(['', 'opus', 'sonnet', 'haiku'])
    expect(rowsOf(cli('sonnet'), new Map()).map((r) => r.name)).toEqual(['Opus', 'Sonnet', 'Haiku'])
    expect(ids(rowsOf(cli('opus'), new Map(), new Map([['c', '']])))).toEqual(['', 'opus', 'sonnet', 'haiku'])
    expect(ids(rowsOf(cli('claude-opus-5-6'), new Map()))).toEqual(['claude-opus-5-6', 'opus', 'sonnet', 'haiku'])
  })

  it('keeps a starred model listed after another one is chosen', () => {
    const list = optionsOf(config([provider('c', 'Claude Code', { kind: 'claude_cli', model: 'sonnet' })], 'c'), statusOf([KEY_KIND]))
    const stars = [JSON.stringify(['c', 'claude-opus-5-6']), 'not json', JSON.stringify(['gone', 'x'])]
    const rows = rowsOf(list, new Map(), new Map(), stars)
    expect(ids(rows)).toEqual(['claude-opus-5-6', 'opus', 'sonnet', 'haiku'])
    expect(ids(favouritesOf(rows, stars))).toEqual(['claude-opus-5-6'])
  })

  it('tags the providers that share a mark, and no other', () => {
    const list = optionsOf(
      config([provider('a', 'Anthropic API'), provider('c', 'Claude Code', { kind: 'claude_cli' }), provider('g', 'Gemini', { kind: 'gemini_cli' })]),
      statusOf([KEY_KIND]),
    )
    expect(Object.fromEntries(railTags(list))).toEqual({ a: 'AA', c: 'CC' })
  })

  it('ignores malformed local preferences', () => {
    expect(favouriteKeys({})).toEqual([])
    expect(favouriteKeys([star, 123, null, star])).toEqual([star])
  })
})

describe('keys and pointer', () => {
  it('reads a digit of any layout', () => {
    expect(['Digit1', 'Numpad9', 'Digit0', 'KeyA'].map(digitOf)).toEqual([1, 9, 0, 0])
  })
  it('picks the step under the pointer, also outside the track', () => {
    expect([-20, 0, 99, 101, 499, 900].map((x) => stepAt(x, 0, 500, 5))).toEqual([0, 0, 0, 1, 4, 4])
  })
  it('walks the scale without wrapping', () => {
    expect([stepByKey('ArrowRight', 4, 5), stepByKey('ArrowLeft', 0, 5), stepByKey('ArrowUp', 1, 5)]).toEqual([4, 0, 2])
    expect([stepByKey('ArrowLeft', -1, 5), stepByKey('End', -1, 3), stepByKey('Home', 2, 3), stepByKey('a', 1, 3)]).toEqual([0, 2, 0, null])
  })
  it('shows only a level the model accepts', () => {
    expect(effortOf({ effort: 'max', efforts: ['low', 'high'] })).toBeNull()
    expect(effortOf({ effort: 'high', efforts: ['low', 'high'] })).toBe('high')
    expect(effortOf({})).toBeNull()
    expect(effortOf(undefined)).toBeNull()
  })
  it('says what is used without a choice, and nothing while that is not known', () => {
    expect([defaultHintOf('low'), defaultHintOf(null), defaultHintOf(undefined)]).toEqual(['shell.model.effort.lowHint', 'shell.model.effort.defaultHint', null])
  })
})

describe('popover place', () => {
  const size = { width: 420, height: 480 }
  const view = { width: 1440, height: 900 }
  it('opens above a trigger at the bottom right, from its right edge', () => {
    expect(placePopover({ left: 900, right: 1060, top: 820, bottom: 852 }, view, size)).toEqual({ left: 640, bottom: 88, top: null, height: 480, origin: 'bottom right' })
  })
  it('opens below a trigger near the top and shrinks to the room there', () => {
    expect(placePopover({ left: 40, right: 200, top: 60, bottom: 92 }, { width: 800, height: 500 }, size)).toEqual({ left: 40, bottom: null, top: 100, height: 392, origin: 'top left' })
  })
  it('lies over the trigger where neither side has room', () => {
    const at = placePopover({ left: 100, right: 260, top: 200, bottom: 232 }, { width: 700, height: 390 }, size)
    expect([at.bottom, at.top, at.height, at.left]).toEqual([8, null, 374, 100])
  })
})
