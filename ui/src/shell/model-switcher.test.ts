import { describe, expect, it } from 'vitest'
import type { KindInfo, ProviderView, TutorConfig } from '../lib/bridge/tutor'
import type { ModelStatus } from '../lib/data/tutor.svelte'
import { optionsOf } from './model-switcher'

const KEY_KIND: KindInfo = { kind: 'anthropic', offered: true, needs_key: true, default_endpoint: 'https://api.anthropic.com' }
const LOCAL_KIND: KindInfo = { kind: 'ollama', offered: true, needs_key: false, default_endpoint: 'http://localhost:11434' }

function provider(id: string, label: string, patch: Partial<ProviderView> = {}): ProviderView {
  return {
    id,
    kind: 'anthropic',
    label,
    endpoint: 'https://api.anthropic.com',
    model: 'claude-sonnet',
    consent_policy: 'auto',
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
