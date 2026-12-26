import { describe, expect, it } from 'vitest'
import { Optimistic } from './optimistic'

function rig(fail: boolean[] = []) {
  const screen: boolean[] = []
  const written: boolean[] = []
  let n = 0
  const values = new Optimistic<boolean>()
  const set = (value: boolean, current: boolean) =>
    values.set('t', value, current, (v) => screen.push(v), async (v) => {
      await Promise.resolve()
      if (fail[n++]) throw new Error('refused')
      written.push(v)
    })
  return { set, screen, written }
}

describe('an optimistic value', () => {
  it('is on screen before the write ends', () => {
    const r = rig()
    void r.set(true, false)
    expect([r.screen, r.written]).toEqual([[true], []])
  })
  it('rolls back a refused write', async () => {
    const r = rig([true])
    await expect(r.set(true, false)).rejects.toThrow('refused')
    expect(r.screen.at(-1)).toBe(false)
  })
  it('keeps the order of two fast presses', async () => {
    const r = rig()
    await Promise.all([r.set(true, false), r.set(false, true)])
    expect([r.written, r.screen.at(-1)]).toEqual([[true, false], false])
  })
  it('ends on what was stored when the second of two presses is refused', async () => {
    const r = rig([false, true])
    const first = r.set(true, false)
    const second = r.set(false, true)
    await first
    await expect(second).rejects.toThrow()
    expect(r.screen.at(-1)).toBe(true)
  })
})
