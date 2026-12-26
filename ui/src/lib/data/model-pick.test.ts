import { describe, expect, it } from 'vitest'
import type { TutorConfig } from '../bridge/tutor'
import { joinPicks, PickQueue, withPick, type Pick } from './model-pick'

const provider = (id: string) => ({ id, kind: 'claude_cli' as const, label: id, endpoint: '', model: 'opus', needs_key: false, has_key: false, key_persistent: false })
const config: TutorConfig = {
  providers: [provider('a'), provider('b')],
  slots: { strong: null, cheap: 'a', vision: null },
  active: 'a',
  keyring: { available: false, enabled: false },
  kinds: [],
  price_table_date: '2026-01-01',
}

/** A host that answers when the test says so. */
function host() {
  const sent: Pick[] = []
  const shown: (Pick | null)[] = []
  const waiting: { resolve: () => void; reject: (e: Error) => void }[] = []
  const queue = new PickQueue(
    (pick) => new Promise<void>((resolve, reject) => { sent.push(pick); waiting.push({ resolve, reject }) }),
    (p) => shown.push(p),
  )
  return { sent, shown, waiting, queue }
}
const tick = () => new Promise((resolve) => setTimeout(resolve))

describe('picks', () => {
  it('shows a pick at once: the provider answers, absent keeps, null is the default', () => {
    expect(withPick(config, null)).toBe(config)
    const next = withPick(config, { provider_id: 'b', effort: 'high' })!
    expect([next.slots.cheap, next.providers[1].model, next.providers[1].effort, next.providers[0].effort]).toEqual(['b', 'opus', 'high', undefined])
    expect(withPick(config, { provider_id: 'a', model: null })!.providers[0].model).toBe('')
  })

  it('does not keep the default effort of the model before', () => {
    const haiku = { ...config, providers: config.providers.map((p) => ({ ...p, default_effort: 'low' as const })) }
    expect(withPick(haiku, { provider_id: 'a', model: 'opus' })!.providers[0].default_effort).toBeUndefined()
    expect(withPick(haiku, { provider_id: 'a', effort: null })!.providers[0].default_effort).toBe('low')
  })

  it('joins picks of one provider and lets another provider replace them', () => {
    expect(joinPicks({ provider_id: 'a', model: 'x' }, { provider_id: 'a', effort: 'low' })).toEqual({ provider_id: 'a', model: 'x', effort: 'low' })
    expect(joinPicks({ provider_id: 'a', model: 'x' }, { provider_id: 'b' })).toEqual({ provider_id: 'b' })
  })

  it('sends one request at a time, the latest effort winning', async () => {
    const { sent, shown, waiting, queue } = host()
    const first = queue.push({ provider_id: 'a', effort: 'low' })
    await tick()
    void queue.push({ provider_id: 'a', effort: 'medium' })
    const last = queue.push({ provider_id: 'a', effort: 'max' })
    expect(sent).toHaveLength(1)
    expect(shown.at(-1)).toEqual({ provider_id: 'a', effort: 'max' })
    waiting[0].resolve()
    await tick()
    expect(sent).toEqual([{ provider_id: 'a', effort: 'low' }, { provider_id: 'a', effort: 'max' }])
    waiting[1].resolve()
    await Promise.all([first, last])
    expect(shown.at(-1)).toBeNull()
  })

  it('drops what waits after a refusal, so the old choice comes back', async () => {
    const { sent, shown, waiting, queue } = host()
    const first = queue.push({ provider_id: 'a', effort: 'low' })
    await tick()
    void queue.push({ provider_id: 'a', effort: 'high' }).catch(() => {})
    waiting[0].reject(new Error('no'))
    await expect(first).rejects.toThrow('no')
    expect(sent).toHaveLength(1)
    expect(shown.at(-1)).toBeNull()
    const again = queue.push({ provider_id: 'b' })
    await tick()
    waiting[1].resolve()
    await again
    expect(sent.at(-1)).toEqual({ provider_id: 'b' })
  })
})
