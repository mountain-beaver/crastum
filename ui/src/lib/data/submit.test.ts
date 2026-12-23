import { describe, expect, it } from 'vitest'
import { SubmitGate } from './submit'

let n = 0
const ids = () => `e-${String(++n).padStart(24, '0')}`

describe('submit gate (acceptance 02-3)', () => {
  it('idempotent: the same answer after its verdict is not sent again, a changed one is', async () => {
    const gate = new SubmitGate(ids)
    const sent: string[] = []
    const send = async (event: string) => (sent.push(event), 'ok')
    expect(await gate.run('a', send)).toBe('ok')
    // The second click of a double click arrives after the first reply.
    expect(await gate.run('a', send)).toBeNull()
    expect(gate.graded('a')).toBe(true)
    expect(await gate.run('b', send)).toBe('ok')
    expect(sent).toHaveLength(2)
    expect(new Set(sent).size).toBe(2)
  })

  it('idempotent: the graded check uses the answer alone, not the evidence that clears after a verdict', async () => {
    const gate = new SubmitGate(ids)
    let calls = 0
    const send = async () => ++calls
    await gate.run('a+confidence 4', send, 'a')
    expect(await gate.run('a+no evidence', send, 'a')).toBeNull()
    expect(calls).toBe(1)
  })

  it('idempotent: a failed send keeps nothing graded, and reset allows the same answer on a new task', async () => {
    const gate = new SubmitGate(ids)
    const events: string[] = []
    await expect(gate.run('a', async (e) => (events.push(e), Promise.reject(new Error('busy'))))).rejects.toThrow('busy')
    expect(gate.graded('a')).toBe(false)
    await gate.run('a', async (e) => events.push(e))
    // The retry replays the same event, so the host keeps one attempt.
    expect(events[0]).toBe(events[1])
    gate.reset()
    expect(gate.graded('a')).toBe(false)
    expect(await gate.run('a', async () => 'again')).toBe('again')
  })

  it('idempotent: a reply that returns after reset or forget marks nothing graded (review: late reply)', async () => {
    for (const clear of ['reset', 'forget'] as const) {
      const gate = new SubmitGate(ids)
      let release: () => void = () => undefined
      const slow = gate.run('a', () => new Promise<string>((r) => (release = () => r('late'))))
      gate[clear]()
      release()
      expect(await slow).toBe('late')
      expect(gate.graded('a')).toBe(false)
      expect(await gate.run('a', async () => 'new')).toBe('new')
    }
  })

  it('idempotent: forget keeps the event of a failed send for its retry, reset does not (review: lab numbers)', async () => {
    const gate = new SubmitGate(ids)
    const events: string[] = []
    const fail = async (e: string) => (events.push(e), Promise.reject(new Error('busy')))
    await expect(gate.run('a', fail)).rejects.toThrow()
    gate.forget()
    await expect(gate.run('a', fail)).rejects.toThrow()
    gate.reset()
    await gate.run('a', async (e) => events.push(e))
    expect(events[0]).toBe(events[1])
    expect(events[2]).not.toBe(events[1])
  })

  it('idempotent: sending another answer lifts the mark of the one graded before (review: A, B fails, A)', async () => {
    const gate = new SubmitGate(ids)
    await gate.run('a', async () => 1)
    await expect(gate.run('b', async () => Promise.reject(new Error('busy')))).rejects.toThrow()
    expect(gate.graded('a')).toBe(false)
    expect(await gate.run('a', async () => 2)).toBe(2)
  })
})
