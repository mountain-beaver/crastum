// Filter "Not holding" and "Work through it with the tutor" in SkillList.svelte.
import { render } from 'svelte/server'
import { describe, expect, it } from 'vitest'
import type { SkillRow } from '../../lib/bridge/places'
import { buildTaskQuote } from '../../lib/data/task-quote'
import { nextSkillsFilter, type SkillsFilter } from './place-view'
import SkillList from './SkillList.svelte'

const skill = (task_id: string, patch: Partial<SkillRow> = {}): SkillRow => ({
  pack_id: 'atlas.ohm',
  task_id,
  title: `Skill ${task_id}`,
  thread_id: 't-ohm',
  subject: 'physics',
  folder_id: null,
  due_utc: 5,
  due: false,
  ready: true,
  firm: 1,
  ...patch,
})

const itemsOf = (html: string) => [...html.matchAll(/<li[^>]*data-testid="place-skill"[^>]*>([\s\S]*?)<\/li>/g)].map((m) => m[1])

describe('SkillList filter and discuss action', () => {
  it('hides the filter when no skill is shaky', () => {
    const html = render(SkillList, { props: { skills: [skill('a', { shaky: false }), skill('b')] } }).body
    expect(html).not.toContain('data-testid="skills-filter"')
    expect(itemsOf(html)).toHaveLength(2)
    expect(html).not.toContain('data-testid="skill-discuss"')
  })

  it('shows the filter under All without discuss buttons, and shows sibling discuss buttons under Not holding', () => {
    const skills = [
      skill('steady', { shaky: false, thread_id: 't-ohm' }),
      skill('shaky-known', { shaky: true, thread_id: 't-ohm', title: 'Current in series' }),
      skill('shaky-unknown', { shaky: true, thread_id: null, title: 'Orphan skill' }),
    ]

    // Under "All": filter visible with both options, all 3 rows rendered, no discuss buttons.
    const allHtml = render(SkillList, { props: { skills, filter: 'all' } }).body
    expect(allHtml).toContain('data-testid="skills-filter"')
    expect(allHtml).toContain('All')
    expect(allHtml).toContain('Not holding')
    expect(itemsOf(allHtml)).toHaveLength(3)
    expect(allHtml).not.toContain('data-testid="skill-discuss"')

    // Under "Not holding": only shaky rows shown; discuss button only when thread_id is known, as a sibling.
    const shakyHtml = render(SkillList, { props: { skills, filter: 'shaky' } }).body
    const items = itemsOf(shakyHtml)
    expect(items).toHaveLength(2)

    // First row (known thread): row button closes before sibling discuss button opens (never nested).
    const first = items[0]
    expect(first).toContain('data-testid="skill-discuss"')
    expect(first).toContain('Work through it with the tutor')
    const rowClose = first.indexOf('</button>')
    const discussOpen = first.indexOf('data-testid="skill-discuss"')
    expect(rowClose).toBeGreaterThan(-1)
    expect(discussOpen).toBeGreaterThan(rowClose)

    // Second row (unknown thread): no button.row and no discuss button.
    expect(items[1]).not.toContain('<button')
    expect(items[1]).not.toContain('data-testid="skill-discuss"')
  })

  it('resets the filter to All when the place changes or nothing is shaky any more', () => {
    const current: SkillsFilter = 'shaky'
    expect(nextSkillsFilter(current, true, false)).toBe('shaky')
    expect(nextSkillsFilter(current, true, true)).toBe('all')
    expect(nextSkillsFilter(current, false, false)).toBe('all')

    // Even if filter prop is "shaky" with no shaky skills, SkillList renders all skills and hides the filter.
    const html = render(SkillList, { props: { skills: [skill('a', { shaky: false })], filter: 'shaky' } }).body
    expect(html).not.toContain('data-testid="skills-filter"')
    expect(itemsOf(html)).toHaveLength(1)
  })

  it('builds a plain excerpt with the skill title and no numbers of misses', () => {
    const excerpt = buildTaskQuote({ prompt: 'Current in series', label: 'Current in series' })
    expect(excerpt).toEqual({ kind: 'excerpt', label: 'Current in series', text: 'Task: Current in series' })
  })
})
