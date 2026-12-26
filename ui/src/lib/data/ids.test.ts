import { describe, expect, it } from 'vitest'
import { generatedRunId, generatedSessionId, MAX_ID } from './ids'

const ID = /^[A-Za-z0-9._-]{1,64}$/

describe('generated session IDs', () => {
  it('stay valid store identifiers and keep the mode whatever the task ID', () => {
    const long = 'task-' + 'x'.repeat(120)
    for (const mode of ['guided', 'solo'] as const) {
      const id = generatedSessionId('gen.percentages-for-shopping-in-four-steps-and-more', 1, long, mode)
      expect(id).toMatch(ID)
      expect(id.length).toBeLessThanOrEqual(MAX_ID)
      expect(id.split('.')[1]).toBe(mode)
    }
  })

  it('differ for long task IDs that share their first 64 characters, and per mode, pack and revision', () => {
    const base = 'step-' + 'a'.repeat(80)
    const ids = new Set([
      generatedSessionId('gen.p', 1, `${base}-1`, 'guided'),
      generatedSessionId('gen.p', 1, `${base}-2`, 'guided'),
      generatedSessionId('gen.p', 1, `${base}-1`, 'solo'),
      generatedSessionId('gen.p', 2, `${base}-1`, 'guided'),
      generatedSessionId('gen.q', 1, `${base}-1`, 'guided'),
    ])
    expect(ids.size).toBe(5)
  })

  it('are stable and readable for ordinary task IDs', () => {
    const a = generatedSessionId('gen.p', 1, 't1', 'guided')
    expect(a).toBe(generatedSessionId('gen.p', 1, 't1', 'guided'))
    expect(a).toMatch(/^s-g[0-9a-f]{16}\.guided\.t1$/)
    // Characters outside the identifier alphabet are left out of the readable part only.
    expect(generatedSessionId('gen.p', 1, 'ü:/', 'solo')).toMatch(/^s-g[0-9a-f]{16}\.solo$/)
  })

  it('placement run IDs are valid and differ per pack', () => {
    const r = generatedRunId('gen.p', 1, 1_700_000_000_000)
    expect(r).toMatch(ID)
    expect(r).not.toBe(generatedRunId('gen.q', 1, 1_700_000_000_000))
  })
})
