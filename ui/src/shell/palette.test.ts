import { afterEach, describe, expect, it, vi } from 'vitest'
import type { MessageSearchHit } from '../lib/bridge/wire'
import { MESSAGE_SEARCH_DELAY_MS, MessageSearchRunner, PER_GROUP, RECENT, paletteGroups, type Entry, type GroupId } from './palette'

const entry = (group: GroupId, label: string, more?: string): Entry => ({ key: `${group}:${label}`, group, label, more, icon: 'sun', run: () => {} })

const many = (group: GroupId, n: number) => Array.from({ length: n }, (_, i) => entry(group, `${group} ${i}`))

const all = [...many('messages', 2), ...many('settings', 2), ...many('actions', 7), ...many('models', 3), ...many('notes', 2), ...many('topics', 12)]

describe('the command palette list', () => {
  it('starts with the latest topics and every action, never messages', () => {
    const groups = paletteGroups('', all, 'en-GB')
    expect(groups.map((g) => g.id)).toEqual(['topics', 'actions'])
    expect(groups[0].entries).toHaveLength(RECENT)
    expect(groups[0].entries[0].label).toBe('topics 0')
    expect(groups[1].entries).toHaveLength(7)
  })

  it('keeps one order of groups with messages always last and caps each of them', () => {
    const groups = paletteGroups('s', all, 'en-GB')
    expect(groups.map((g) => g.id)).toEqual(['topics', 'notes', 'models', 'actions', 'settings', 'messages'])
    expect(groups[0].entries).toHaveLength(PER_GROUP)
    expect(groups[groups.length - 1].id).toBe('messages')
  })

  it('puts a match in the name before one in the further words', () => {
    const found = paletteGroups('ohm', [entry('topics', 'Circuits', 'Ohm law'), entry('topics', "Ohm's law")], 'en-GB')
    expect(found[0].entries.map((e) => e.label)).toEqual(["Ohm's law", 'Circuits'])
  })

  it('has no groups when nothing is found', () => {
    expect(paletteGroups('qqqq', all.filter((e) => e.group !== 'messages'), 'en-GB')).toEqual([])
  })
})

describe('search words', () => {
  it('finds a topic by an everyday word, after the hits in a name', () => {
    const list = [{ ...entry('topics', 'Slope of a line'), words: ['наклон кривой', 'Steigung'] }, entry('topics', 'Steigung im Alltag'), entry('topics', 'Other', 'steigung in the text')]
    expect(paletteGroups('steigung', list, 'en-GB')[0].entries.map((e) => e.label)).toEqual(['Steigung im Alltag', 'Slope of a line', 'Other'])
    expect(paletteGroups('наклон', list, 'ru-RU')[0].entries.map((e) => e.label)).toEqual(['Slope of a line'])
  })
})

describe('message search runner', () => {
  afterEach(() => {
    vi.useRealTimers()
  })

  it('debounces by 150 ms, skips queries under 2 chars, and drops late or post-close answers', async () => {
    vi.useFakeTimers()
    const resolvers = new Map<string, (hits: MessageSearchHit[]) => void>()
    const queries: string[] = []
    const search = (q: string) =>
      new Promise<MessageSearchHit[]>((resolve) => {
        queries.push(q)
        resolvers.set(q, resolve)
      })

    let shown: readonly MessageSearchHit[] = []
    const runner = new MessageSearchRunner(search, (hits) => (shown = hits))

    // Shorter than 2 characters does not call the host.
    runner.update(true, 'a')
    vi.advanceTimersByTime(MESSAGE_SEARCH_DELAY_MS)
    expect(queries).toEqual([])

    // Start first query and let debounce fire.
    runner.update(true, 'first')
    vi.advanceTimersByTime(MESSAGE_SEARCH_DELAY_MS)
    expect(queries).toEqual(['first'])

    // Type a newer query before the first answer arrives: clears old rows and fires second query.
    runner.update(true, 'second')
    expect(shown).toEqual([])
    vi.advanceTimersByTime(MESSAGE_SEARCH_DELAY_MS)
    expect(queries).toEqual(['first', 'second'])

    // Second answer arrives first.
    const hit2: MessageSearchHit = { thread_id: 't-2', message_id: 'm-2', snippet: 'second hit' }
    resolvers.get('second')?.([hit2])
    await Promise.resolve()
    expect(shown).toEqual([hit2])

    // Late answer for 'first' arrives afterwards and must be dropped.
    const hit1: MessageSearchHit = { thread_id: 't-1', message_id: 'm-1', snippet: 'first hit' }
    resolvers.get('first')?.([hit1])
    await Promise.resolve()
    expect(shown).toEqual([hit2])

    // Start a third query, close the dialog before its answer arrives: answer is dropped.
    runner.update(true, 'third')
    expect(shown).toEqual([])
    vi.advanceTimersByTime(MESSAGE_SEARCH_DELAY_MS)
    runner.update(false, 'third')
    resolvers.get('third')?.([{ thread_id: 't-3', message_id: 'm-3', snippet: 'third hit' }])
    await Promise.resolve()
    expect(shown).toEqual([])
  })

  it('swallows host errors without keeping stale rows', async () => {
    vi.useFakeTimers()
    let shown: readonly MessageSearchHit[] = [{ thread_id: 't-old', message_id: 'm-old', snippet: 'old' }]
    const runner = new MessageSearchRunner(
      () => Promise.reject(new Error('network')),
      (hits) => (shown = hits),
    )

    runner.update(true, 'fail')
    expect(shown).toEqual([])
    vi.advanceTimersByTime(MESSAGE_SEARCH_DELAY_MS)
    await Promise.resolve()
    await Promise.resolve()
    expect(shown).toEqual([])
  })
})
