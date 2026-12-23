import { describe, expect, it } from 'vitest'
import type { ConsentPolicy, ProviderView, TutorConfig } from '../../lib/bridge/tutor'
import type { SyncStatus } from '../../lib/bridge/sync'
import { aboutLine, dataHomeLine, modelHomeLine, modelMark, privacyLead, syncMark, type DataState } from './summary'

const NOW = Date.UTC(2026, 11, 22, 12, 0)

const provider = (over: Partial<ProviderView> = {}) =>
  ({ id: 'claude', label: 'Claude Code', kind: 'claude_code', consent_policy: 'every' as ConsentPolicy, ...over }) as ProviderView

const config = (providers: ProviderView[], slot: string | null = providers[0]?.id ?? null) =>
  ({ providers, slots: { cheap: slot, strong: slot, vision: slot } }) as unknown as TutorConfig

const status = (over: Partial<SyncStatus> = {}): SyncStatus => ({
  state: 'idle',
  code: null,
  last_synced_utc: NOW - 4 * 60_000,
  waiting_out: 0,
  waiting_in: 0,
  stopped: [],
  ...over,
})

const data = (over: Partial<DataState> = {}): DataState => ({
  web: false,
  problem: null,
  inventory: null,
  sync: status(),
  syncConfig: null,
  syncFailed: false,
  now: NOW,
  ...over,
})

describe('the dots of the rail', () => {
  it('marks a model that answers or needs attention, and nothing without one', () => {
    expect(modelMark('ready')).toBe('good')
    expect(modelMark('attention')).toBe('warning')
    expect(modelMark('signIn')).toBe('warning')
    expect(modelMark('failed')).toBe('warning')
    expect(modelMark('local')).toBe(null)
  })

  it('is green only for a sync that is up to date', () => {
    expect(syncMark(status(), false)).toBe('good')
    expect(syncMark(status({ last_synced_utc: null }), false)).toBe(null)
    // Sent within seconds: not a call for attention, not in sync either.
    expect(syncMark(status({ waiting_out: 1 }), false)).toBe(null)
    expect(syncMark(status({ state: 'syncing' }), false)).toBe(null)
    expect(syncMark(status({ state: 'off' }), false)).toBe(null)
    expect(syncMark(null, false)).toBe(null)
  })

  it('warns when changes wait, a change stopped or something failed', () => {
    for (const s of [status({ waiting_in: 2 }), status({ state: 'waiting' }), status({ state: 'attention' }), status({ state: 'paused_restore' })]) {
      expect(syncMark(s, false), s.state).toBe('warning')
    }
    expect(syncMark(null, true)).toBe('warning')
  })
})

describe('the state lines of the narrow list', () => {
  it('says who answers and how it asks', () => {
    const p = provider()
    expect(modelHomeLine({ web: false, ready: true, config: config([p]) }, p, 'ready')).toContain('Claude Code')
    expect(modelHomeLine({ web: false, ready: true, config: config([]) }, undefined, 'local')).not.toContain('undefined')
  })

  it('counts topics with the right form and says when it synced', () => {
    const inventory = { threads: 1 } as DataState['inventory']
    expect(dataHomeLine(data({ inventory }))).toBe('Synced 4m ago · 1 topic')
  })

  it('puts a storage failure before everything else', () => {
    expect(dataHomeLine(data({ problem: 'Saving failed' }))).toBe('Saving failed')
  })

  it('leaves out the update check while it is unknown', () => {
    expect(aboutLine('0.1.0', false, null)).toBe('v0.1.0')
  })
})

describe('the first sentences of Privacy', () => {
  const lead = (providers: ProviderView[], slot?: string | null) =>
    privacyLead({ web: false, ready: true, config: config(providers, slot) }).join(' ')

  it('names where questions go', () => {
    expect(lead([provider()])).toContain('Claude Code')
  })

  it('claims this computer only for Ollama', () => {
    const local = lead([provider({ id: 'o', label: 'Ollama', kind: 'ollama' })])
    const remote = lead([provider()])
    expect(local).not.toBe(remote.replace('Claude Code', 'Ollama'))
  })

  it('does not name a provider that no job uses', () => {
    expect(lead([provider()], null)).not.toContain('Claude Code')
  })

  it('claims nothing about answers while the model settings are unread', () => {
    const unread = privacyLead({ web: false, ready: true, config: null }).join(' ')
    expect(unread).not.toBe(lead([], null))
  })
})
