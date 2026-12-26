import { SUBJECTS, type SkillRow } from '../../lib/bridge/places'
import { t } from '../../lib/i18n'

export const duration = (n: number) => t('practice.pick.time', { n: Math.ceil(n / 2) })

export function bySubject(skills: SkillRow[]) {
  return SUBJECTS.map(subject => {
    const rows = skills.filter(row => row.subject === subject)
    const due = rows.filter(row => row.due)
    return { subject, rows, due }
  }).filter(group => group.rows.length).sort((a, b) => b.due.length - a.due.length)
}

export function calendarDays(skills: SkillRow[], now: Date) {
  return Array.from({ length: 14 }, (_, i) => {
    const day = new Date(now.getFullYear(), now.getMonth(), now.getDate() + i)
    const end = new Date(day).setDate(day.getDate() + 1)
    const rows = skills.filter(row => row.due ? i === 0 : row.due_utc < end && (!i || row.due_utc >= day.getTime()))
    return { day, rows }
  })
}

