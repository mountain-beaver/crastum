import { describe, expect, it } from 'vitest'
import type { SkillRow } from '../../lib/bridge/places'
import { bySubject, calendarDays } from './schedule'

const now = new Date(2026, 11, 31, 14)
function skill(subject: SkillRow['subject'], due: boolean, date: Date): SkillRow {
  return {
    subject, due, due_utc: date.getTime(), ready: true, firm: 2, pack_id: 'p', task_id: 't',
    title: 'Angles', folder_id: null, thread_id: null,
  }
}

describe('review entry', () => {
  it('uses the host due flag and local midnight across years', () => {
    const rows = [
      skill('languages', true, new Date(2026, 11, 27)),
      skill('physics', false, new Date(2026, 11, 31, 23, 59)),
      skill('mathematics', false, new Date(2027, 0, 1)),
      skill('languages', false, new Date(2027, 0, 14)),
    ]
    const days = calendarDays(rows, now)
    expect(days).toHaveLength(14)
    expect(days[0].rows).toEqual(rows.slice(0, 2))
    expect(days[1].rows).toEqual([rows[2]])
    expect(days.flatMap(d => d.rows)).toHaveLength(3)
  })

  it('sorts by due count, keeps future subjects and omits empty ones', () => {
    const rows = [skill('languages', false, now), ...Array.from({ length: 60 }, () => skill('physics', true, now))]
    expect(bySubject(rows).map(g => [g.subject, g.due.length])).toEqual([['physics', 60], ['languages', 0]])
    expect(bySubject([])).toEqual([])
  })
})
