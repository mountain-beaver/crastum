// The cost meter: a failed read has a reason and can be repeated; one request in words.
import { describe, expect, it } from 'vitest'
import type { MeterRecord, MeterView, TutorPort } from '../../../lib/bridge/tutor'
import { refusal } from './fake-port.fixture'
import { costKind, costText, Meter, tokensText } from './meter.svelte'

const record = (cost: MeterRecord['cost'], input: number | null = 10): MeterRecord => ({
  request_id: 'r',
  skill: 'hint',
  provider: 'ollama',
  model: 'm',
  outcome: 'valid',
  duration_ms: 1,
  usage: { input_tokens: input, output_tokens: 2 },
  cost,
})

describe('cost meter', () => {
  it('words cost and tokens, unknown ones too', () => {
    expect([costKind(record({ kind: 'local' })), costKind(record({ kind: 'none' }))]).toEqual(['local', 'unknown'])
    expect(costText(record({ kind: 'estimated', usd: 0.5, table_date: '', source: '' }))).toBe('$0.50')
    expect(tokensText(record({ kind: 'local' }))).toBe('10 in · 2 out')
    expect(tokensText(record({ kind: 'local' }, null))).toBe('tokens not reported')
  })

  it('counts the whole input, cached parts too, also of a stopped reply', () => {
    const r = record({ kind: 'local' }, 2)
    const usage = { input_tokens: 2, output_tokens: 40, cache_read_tokens: 1925, cache_write_tokens: 1402 }
    expect(tokensText({ ...r, usage })).toBe('3329 in · 40 out')
    expect(tokensText({ ...r, usage: { ...usage, output_tokens: null } })).toBe('3329 in · output not reported')
    expect(tokensText({ ...r, usage: { ...usage, input_tokens: null, cache_write_tokens: null } })).toBe('1925 in · 40 out')
  })

  it('keeps the reason of a failed read and clears it on the next good one', async () => {
    let fail = true
    const view = { recent: [] } as unknown as MeterView
    const port = {
      host: 'native',
      meterGet: async () => (fail ? Promise.reject(refusal('internal')) : view),
    } as unknown as TutorPort
    const meter = new Meter()
    await meter.read(port)
    expect([meter.view, meter.failed]).toEqual([null, 'internal'])
    fail = false
    await meter.read(port)
    expect([meter.view, meter.failed]).toEqual([view, null])
  })
})
