import { describe, expect, it } from 'vitest'
import type { ProgramSubscription } from '../bridge/tutor'
import { FRESH_MS, limitReset, limitText, planText, Subscriptions } from './subscriptions.svelte'

const claude: ProgramSubscription = {
  kind: 'claude_cli',
  plan: 'max',
  models: [{ id: 'opus', name: 'Opus 5.6' }, { id: 'x-1', name: 'Model X' }, { id: 'claude-opus-5-6', name: 'Something else' }],
  limits: [],
}

describe('subscriptions', () => {
  it('are read once a minute at most, and an empty answer keeps the last one', async () => {
    let now = 0
    const answers: (ProgramSubscription[] | Error)[] = [[claude], [{ kind: 'claude_cli', plan: null, models: [], limits: [] }], new Error('no'), []]
    let asked = 0
    const s = new Subscriptions({
      now: () => now,
      port: () => ({
        subscriptions: async () => {
          const a = answers[asked++]
          if (a instanceof Error) throw a
          return a
        },
      }),
    })
    await Promise.all([s.refresh(), s.refresh()])
    await s.refresh()
    expect([asked, s.of('claude_cli')?.plan]).toEqual([1, 'max'])
    for (const plan of ['max', 'max', undefined]) {
      now += FRESH_MS
      await s.refresh()
      expect(s.of('claude_cli')?.plan).toBe(plan)
    }
    expect(asked).toBe(4)
  })

  it('are read again at once when a program was connected meanwhile', async () => {
    const answers: ProgramSubscription[][] = [[], [claude]]
    const s = new Subscriptions({ now: () => 0, port: () => ({ subscriptions: async () => answers.shift() ?? [] }) })
    const first = s.refresh()
    await Promise.all([first, s.refresh(true)])
    expect(s.of('claude_cli')?.plan).toBe('max')
  })

  it('name a model only where its ID says less', async () => {
    const s = new Subscriptions({ now: () => 0, port: () => ({ subscriptions: async () => [claude] }) })
    await s.refresh()
    const names = ['opus', 'x-1', 'claude-opus-5-6', 'haiku'].map((id) => s.modelName('claude_cli', id))
    expect(names).toEqual(['Opus 5.6', 'Model X', undefined, undefined])
  })

  it('say the plan in words', () => {
    expect(planText('claude_cli', 'max')).toBe('Claude Max')
    expect(planText('codex_cli', 'plus')).toBe('ChatGPT Plus')
    expect(planText('codex_cli', 'self_serve-business')).toBe('ChatGPT Self Serve Business')
    expect(planText('claude_cli', 'api_key')).toBe('API key, paid by use')
    expect([planText('codex_cli', 'chatgpt'), planText('claude_cli', null)]).toEqual([null, null])
  })

  it('say what is left of a limit and when it starts anew', () => {
    const now = Date.UTC(2026, 11, 25, 12)
    const at = (hours: number) => now / 1000 + hours * 3600
    const five = limitText({ minutes: 300, used: 16, resets_utc: at(3) }, now)
    expect([five.window, five.left, five.state, five.out]).toEqual(['5 hours', 84, '84% left', false])
    expect(five.resets).toMatch(/^resets \d/)
    const week = limitText({ minutes: 10_080, used: 100, resets_utc: at(30) }, now)
    expect([week.window, week.left, week.resets, week.out]).toEqual(['1 week', 0, '', true])
    expect(week.state).toMatch(/^used up until .*Dec/)
    // Read before the window ended: the next one is empty.
    expect(limitText({ minutes: 300, used: 100, resets_utc: at(-1) }, now)).toMatchObject({ left: 100, state: '100% left', resets: '', out: false })
    expect(limitText({ minutes: 2880, used: 100, resets_utc: null }, now)).toMatchObject({ window: '2 days', state: 'used up' })
  })

  it('finds the latest future reset of used-up windows, or null', () => {
    const now = Date.UTC(2026, 11, 25, 12)
    const at = (hours: number) => now / 1000 + hours * 3600
    // None used up.
    expect(limitReset([], now)).toBeNull()
    expect(limitReset([{ minutes: 300, used: 99, resets_utc: at(2) }], now)).toBeNull()
    // One used up.
    expect(limitReset([{ minutes: 300, used: 100, resets_utc: at(3) }], now)).toBe(at(3) * 1000)
    // Two used-up windows: latest reset wins so both have opened again.
    expect(
      limitReset(
        [
          { minutes: 300, used: 100, resets_utc: at(2) },
          { minutes: 10_080, used: 105, resets_utc: at(30) },
        ],
        now,
      ),
    ).toBe(at(30) * 1000)
    // Non-used-up later window is ignored.
    expect(
      limitReset(
        [
          { minutes: 300, used: 100, resets_utc: at(2) },
          { minutes: 10_080, used: 40, resets_utc: at(30) },
        ],
        now,
      ),
    ).toBe(at(2) * 1000)
    // A used-up window without a reset time makes the combined reset unknown.
    expect(limitReset([{ minutes: 300, used: 100, resets_utc: null }], now)).toBeNull()
    expect(
      limitReset(
        [
          { minutes: 300, used: 100, resets_utc: at(2) },
          { minutes: 10_080, used: 100, resets_utc: null },
        ],
        now,
      ),
    ).toBeNull()
    // A non-used-up window with null reset does not hide a used-up window's reset.
    expect(
      limitReset(
        [
          { minutes: 300, used: 100, resets_utc: at(2) },
          { minutes: 10_080, used: 50, resets_utc: null },
        ],
        now,
      ),
    ).toBe(at(2) * 1000)
    // Already past (or right now): never return a past time.
    expect(limitReset([{ minutes: 300, used: 100, resets_utc: at(-1) }], now)).toBeNull()
    expect(limitReset([{ minutes: 300, used: 100, resets_utc: at(0) }], now)).toBeNull()
    expect(
      limitReset(
        [
          { minutes: 300, used: 100, resets_utc: at(-1) },
          { minutes: 10_080, used: 100, resets_utc: at(4) },
        ],
        now,
      ),
    ).toBe(at(4) * 1000)
  })
})
