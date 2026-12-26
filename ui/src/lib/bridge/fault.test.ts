import { describe, expect, it } from 'vitest'
import { faultPort, parseFaults, withFaults } from './fault'
import type { ContentPort } from './port'

function fakePort(): ContentPort & { calls: string[] } {
  const calls: string[] = []
  const port = {
    calls,
    host: 'web',
    planGraph: async () => (calls.push('planGraph'), { nodes: [] }),
    calibration: async () => (calls.push('calibration'), []),
    labPack: async () => (calls.push('labPack'), {}),
  }
  return port as unknown as ContentPort & { calls: string[] }
}

describe('fault hook (test build only)', () => {
  it('parses names, counts and ignores unknown calls', () => {
    const m = parseFaults('?route=plan&atlas_fault=planGraph:2,calibration,nope:1,labPack:0')
    expect(m.get('planGraph')).toBe(2)
    expect(m.get('calibration')).toBe(Infinity)
    expect(m.has('nope')).toBe(false)
    expect(m.get('labPack')).toBe(0)
    expect(parseFaults('').size).toBe(0)
  })

  it('fails the named call the given number of times, then lets it through', async () => {
    const p = fakePort()
    const f = faultPort(p, '?atlas_fault=planGraph:1')
    await expect(f.planGraph({})).rejects.toMatchObject({ code: 'internal', retryable: true })
    await expect(f.planGraph({})).resolves.toEqual({ nodes: [] })
    // Other calls are never touched.
    await expect(f.calibration()).resolves.toEqual([])
    expect(p.calls).toEqual(['planGraph', 'calibration'])
  })

  it('fails every call until cleared', async () => {
    const f = faultPort(fakePort(), '?atlas_fault=calibration')
    await expect(f.calibration()).rejects.toMatchObject({ code: 'internal' })
    await expect(f.calibration()).rejects.toMatchObject({ code: 'internal' })
    ;(globalThis as unknown as { __atlasFault: { clear(): void } }).__atlasFault.clear()
    await expect(f.calibration()).resolves.toEqual([])
  })

  it('counts the calls that reach the port, failed or not', async () => {
    const f = faultPort(fakePort(), '?atlas_fault=calibration:1')
    const g = globalThis as unknown as { __atlasFault: { calls(): Record<string, number> } }
    await expect(f.calibration()).rejects.toMatchObject({ code: 'internal' })
    await expect(f.calibration()).resolves.toEqual([])
    expect(g.__atlasFault.calls()).toEqual({ calibration: 2 })
    ;(g.__atlasFault as unknown as { clear(): void }).clear()
    await expect(f.calibration()).resolves.toEqual([])
    expect(g.__atlasFault.calls()).toEqual({ calibration: 3 })
  })

  it('is the identity in any build that did not turn the hook on', () => {
    const p = fakePort()
    // Vitest runs with mode "test": the hook is off, as in a release build.
    expect(withFaults(p)).toBe(p)
  })
})
