import { formatDate, formatNumber, t, tn } from './i18n'

/** Fixed four-decimal display of a unit-circle coordinate; never shows "-0.0000". */
export function formatCoordinate(value: number): string {
  if (!Number.isFinite(value)) throw new RangeError('coordinate must be finite')
  // Round the magnitude so that halves round away from zero on both sides.
  const magnitude = Math.round(Math.abs(value) * 10_000) / 10_000
  return (value < 0 && magnitude !== 0 ? '-' : '') + magnitude.toFixed(4)
}

const weekday = (d: Date) => formatDate(d, { weekday: 'short' })
const shortDate = (d: Date) => formatDate(d, { day: 'numeric', month: 'short' })

/**
 * Compact relative time for lists: "now", "32m", "2h", "Yesterday", "Mon", then "3 Dec".
 * Calendar days are compared, so 23:50 yesterday is "Yesterday" even if under 24 h ago.
 */
export function relativeTime(date: Date, now: Date): string {
  const minutes = Math.max(0, Math.floor((now.getTime() - date.getTime()) / 60_000))
  if (minutes < 1) return t('time.now')
  const day = (d: Date) => new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime()
  const days = Math.round((day(now) - day(date)) / 86_400_000)
  if (days === 0) return minutes < 60 ? t('time.minutes', { n: minutes }) : t('time.hours', { n: Math.floor(minutes / 60) })
  if (days === 1) return t('time.yesterday')
  if (days < 7) return weekday(date)
  return shortDate(date)
}

const clock = (d: Date) => formatDate(d, { hour: '2-digit', minute: '2-digit' })
const dayMonth = (d: Date) => formatDate(d, { weekday: 'short', day: 'numeric', month: 'short' })

/** A past moment by the clock: "14:05" today, "Mon 21 Dec, 14:05" on another day. */
export function momentText(date: Date, now: Date): string {
  const time = clock(date)
  return date.toDateString() === now.toDateString() ? time : `${dayMonth(date)}, ${time}`
}

/** When something falls due, from now on: "now", "in 40 min", "in 5 h", "tomorrow at 09:30", "in 3 days, Sat 20 Dec". */
export function dueText(due: Date, now: Date): string {
  const minutes = Math.ceil((due.getTime() - now.getTime()) / 60_000)
  if (minutes <= 0) return t('time.dueNow')
  if (minutes < 60) return t('time.inMinutes', { n: minutes })
  const day = (d: Date) => new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime()
  const days = Math.round((day(due) - day(now)) / 86_400_000)
  if (days === 0) return t('time.inHours', { n: Math.round(minutes / 60) })
  if (days === 1) return t('time.tomorrow', { time: clock(due) })
  return tn('time.inDays', days, { date: dayMonth(due) })
}

/** The learner's local midnight before `now` (the start of their review day). */
export function localDayStart(now: Date): number {
  return new Date(now.getFullYear(), now.getMonth(), now.getDate()).getTime()
}

/** Storage size for people: "0 KB" when empty, "< 1 KB" for a few bytes, then "1.5 KB". */
export function formatKilobytes(bytes: number): string {
  if (bytes <= 0) return t('common.size.kb', { n: '0' })
  const kb = bytes / 1024
  return kb < 1 ? t('common.size.underOneKb') : t('common.size.kb', { n: formatNumber(kb, { maximumFractionDigits: 1 }) })
}

/** Time `minutesAgo` before `now`. */
export function minutesBefore(now: Date, minutesAgo: number): Date {
  return new Date(now.getTime() - minutesAgo * 60_000)
}
