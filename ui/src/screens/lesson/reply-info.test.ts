import { describe, expect, it } from 'vitest'
import type { ContextSummary } from '../../lib/bridge/chat'
import { infoRows } from './reply-info'

const base: ContextSummary = {
  provider: 'ollama',
  provider_label: 'Local',
  model: 'm',
  mode: 'explain',
  history_turns: 0,
  sent_chars: 0,
  attachment: null,
  scene: false,
  input_tokens: 3,
  output_tokens: 5,
  cost: { kind: 'local' },
}

const valueOf = (rows: ReturnType<typeof infoRows>, key: string) => rows.find((r) => r.key === key)?.values

describe('infoRows', () => {
  it('reports a local cost and the token counts', () => {
    const rows = infoRows(base, 'Local · m')
    expect(valueOf(rows, 'model')).toEqual(['Local · m'])
    expect(valueOf(rows, 'mode')).toEqual(['Explain'])
    expect(valueOf(rows, 'tokens')).toEqual(['3 in, 5 out'])
    expect(valueOf(rows, 'cost')).toEqual(['Free, runs on this computer'])
    expect(rows.map((r) => r.label)).toEqual(['Answered by', 'Mode', 'Tokens', 'Cost', 'Sent with your question'])
  })

  it('reports an estimated price', () => {
    const rows = infoRows({ ...base, cost: { kind: 'estimated', usd: 0.05, table_date: '2026-01-01', source: 'table' } }, 'Claude · sonnet')
    expect(valueOf(rows, 'cost')).toEqual(['About $0.05'])
  })

  it('never shows an unknown cost as $0', () => {
    const rows = infoRows({ ...base, cost: { kind: 'unknown', reason: 'custom_endpoint' } }, 'Local · m')
    expect(valueOf(rows, 'cost')).toEqual(['Not reported'])
    expect(valueOf(rows, 'cost')?.join(' ')).not.toContain('$0')
    const noPrice = infoRows({ ...base, cost: { kind: 'estimated', usd: NaN, table_date: '', source: '' } as never }, 'Local · m')
    expect(valueOf(noPrice, 'cost')).toEqual(['Not reported'])
  })

  it('reports unknown tokens when the provider gave none', () => {
    const rows = infoRows({ ...base, input_tokens: null, output_tokens: null }, 'Local · m')
    expect(valueOf(rows, 'tokens')).toEqual(['Not reported'])
  })

  it('survives an empty or malformed summary', () => {
    const rows = infoRows({} as ContextSummary, '')
    for (const row of rows) expect(row.values).toEqual(['Not reported'])
    expect(valueOf(rows, 'sent')).toBeUndefined()
    const bad = infoRows(
      {
        mode: 'bogus',
        history_turns: 'many',
        sent_chars: NaN,
        scene: 'yes',
        attachment: 'photo',
        input_tokens: '3',
        output_tokens: 5,
        cost: null,
      } as unknown as ContextSummary,
      'Claude · sonnet',
    )
    expect(valueOf(bad, 'model')).toEqual(['Claude · sonnet'])
    expect(valueOf(bad, 'mode')).toEqual(['Not reported'])
    expect(valueOf(bad, 'tokens')).toEqual(['Not reported'])
    expect(valueOf(bad, 'cost')).toEqual(['Not reported'])
    expect(valueOf(bad, 'sent')).toBeUndefined()
    expect(JSON.stringify(bad)).not.toMatch(/undefined|NaN/)
  })

  it('leaves out earlier messages when no history was sent', () => {
    const rows = infoRows({ ...base, history_turns: 0, sent_chars: 1234, scene: true, attachment: 'note' }, 'Local · m')
    const sent = valueOf(rows, 'sent') ?? []
    expect(sent).toEqual(['The state of the interactive model', 'Attached notes', '1,234 characters in total'])
    expect(sent.join(' ')).not.toContain('earlier')
  })

  it('lists earlier messages when there was history', () => {
    const one = infoRows({ ...base, history_turns: 1, sent_chars: 12 }, 'Local · m')
    expect(valueOf(one, 'sent')).toEqual(['1 earlier message', '12 characters in total'])
    const many = infoRows({ ...base, history_turns: 3, sent_chars: 12, attachment: 'excerpt' }, 'Local · m')
    expect(valueOf(many, 'sent')).toEqual(['3 earlier messages', 'Attached excerpt', '12 characters in total'])
  })
})
