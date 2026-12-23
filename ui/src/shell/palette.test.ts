import { describe, expect, it } from 'vitest'
import { PER_GROUP, RECENT, paletteGroups, type Entry, type GroupId } from './palette'

const entry = (group: GroupId, label: string, more?: string): Entry => ({ key: `${group}:${label}`, group, label, more, icon: 'sun', run: () => {} })

const many = (group: GroupId, n: number) => Array.from({ length: n }, (_, i) => entry(group, `${group} ${i}`))

const all = [...many('settings', 2), ...many('actions', 7), ...many('models', 3), ...many('notes', 2), ...many('topics', 12)]

describe('the command palette list', () => {
  it('starts with the latest topics and every action', () => {
    const groups = paletteGroups('', all, 'en-GB')
    expect(groups.map((g) => g.id)).toEqual(['topics', 'actions'])
    expect(groups[0].entries).toHaveLength(RECENT)
    expect(groups[0].entries[0].label).toBe('topics 0')
    expect(groups[1].entries).toHaveLength(7)
  })

  it('keeps one order of groups and caps each of them', () => {
    const groups = paletteGroups('s', all, 'en-GB')
    expect(groups.map((g) => g.id)).toEqual(['topics', 'notes', 'models', 'actions', 'settings'])
    expect(groups[0].entries).toHaveLength(PER_GROUP)
  })

  it('puts a match in the name before one in the further words', () => {
    const found = paletteGroups('ohm', [entry('topics', 'Circuits', 'Ohm law'), entry('topics', "Ohm's law")], 'en-GB')
    expect(found[0].entries.map((e) => e.label)).toEqual(["Ohm's law", 'Circuits'])
  })

  it('has no groups when nothing is found', () => {
    expect(paletteGroups('qqqq', all, 'en-GB')).toEqual([])
  })
})
