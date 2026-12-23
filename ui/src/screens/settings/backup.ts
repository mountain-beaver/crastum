// Backup file format of the demo preferences (Settings > Data). Pure functions, no storage:
// a backup is untrusted input, so every value is validated and reduced to a known shape
// before anything is saved. Unknown keys are ignored and counted.
import { content } from '../../lib/bridge/content'

export const BACKUP_FORMAT = 'atlas-backup'
export const BACKUP_VERSION = 1
/** Largest backup file accepted, in bytes. */
// Above what the library can hold (50 texts of 256 KiB, JSON-escaped), so a backup made here always imports.
export const BACKUP_MAX_BYTES = 16 * 1024 * 1024
/** Largest imported text, in bytes of UTF-16 text (the Library accepts 256 KiB files). */
export const IMPORTED_TEXT_MAX = 262144
/** Longest stored file name; the Library shortens longer names when it attaches a file. */
export const IMPORTED_NAME_MAX = 200
/** Imported texts are stamped with the real clock: accept 2000-01-01 up to one day ahead. */
const ADDED_MIN = Date.UTC(2000, 0, 1)
const ADDED_AHEAD_MS = 24 * 60 * 60 * 1000

export interface ImportedText {
  id: string
  name: string
  text: string
  /** Epoch milliseconds when it was attached. */
  added: number
}

export interface SavedNote {
  id: string
  topic: string
  text: string
}

export type BackupKey = 'theme' | 'grid' | 'mode' | 'skills.off' | 'library.imported' | 'library.notes'

/** Keys stored on this device. `theme` is stored as plain text (theme-init.js reads it before first paint). */
export const BACKUP_KEYS: readonly BackupKey[] = ['theme', 'grid', 'mode', 'skills.off', 'library.imported', 'library.notes']

type Values = Partial<Record<BackupKey, unknown>>

const isObject = (v: unknown): v is Record<string, unknown> => typeof v === 'object' && v !== null && !Array.isArray(v)
const isString = (v: unknown, max: number): v is string => typeof v === 'string' && v.length <= max

const validators: Record<BackupKey, (v: unknown) => unknown> = {
  theme: (v) => (v === 'dark' || v === 'light' || v === 'auto' ? v : undefined),
  grid: (v) => (typeof v === 'boolean' ? v : undefined),
  mode: (v) => (v === 'guided' || v === 'solo' ? v : undefined),
  'skills.off': (v) => {
    if (!Array.isArray(v)) return undefined
    const known = new Set(content.skills().map((s) => s.id))
    return [...new Set(v.filter((id): id is string => typeof id === 'string' && known.has(id)))]
  },
  // List validators drop a bad entry and keep the good ones (one broken item must not cost the
  // whole list), and keep the first of repeated ids (the screens key their lists by id).
  'library.imported': (v) => {
    if (!Array.isArray(v)) return undefined
    const out: ImportedText[] = []
    const ids = new Set<string>()
    const latest = Date.now() + ADDED_AHEAD_MS
    for (const e of v) {
      if (out.length >= 50) break
      if (!isObject(e) || !isString(e.id, 64) || ids.has(e.id)) continue
      if (!isString(e.name, IMPORTED_NAME_MAX) || !isString(e.text, IMPORTED_TEXT_MAX)) continue
      if (typeof e.added !== 'number' || !Number.isFinite(e.added) || e.added < ADDED_MIN || e.added > latest) continue
      if (Number.isNaN(new Date(e.added).getTime())) continue
      ids.add(e.id)
      out.push({ id: e.id, name: e.name, text: e.text, added: e.added })
    }
    return out
  },
  'library.notes': (v) => {
    if (!Array.isArray(v)) return undefined
    const topics = new Set(content.topics().map((t) => t.id as string))
    const out: SavedNote[] = []
    const ids = new Set<string>()
    for (const e of v) {
      if (out.length >= 200) break
      if (!isObject(e) || !isString(e.id, 64) || ids.has(e.id) || !isString(e.text, 4000)) continue
      if (typeof e.topic !== 'string' || !topics.has(e.topic)) continue
      ids.add(e.id)
      out.push({ id: e.id, topic: e.topic, text: e.text })
    }
    return out
  },
}

export function sanitize(key: BackupKey, value: unknown): unknown {
  return validators[key](value)
}

export type ParsedBackup =
  | { ok: true; items: Values; ignored: number }
  | { ok: false; reason: 'too-large' | 'not-json' | 'not-backup' | 'newer' | 'empty' }

/** Reads a backup file's text. Never throws. */
export function parseBackup(text: string, bytes = text.length): ParsedBackup {
  if (bytes > BACKUP_MAX_BYTES) return { ok: false, reason: 'too-large' }
  let data: unknown
  try {
    data = JSON.parse(text)
  } catch {
    return { ok: false, reason: 'not-json' }
  }
  if (!isObject(data) || data.format !== BACKUP_FORMAT || !isObject(data.items)) return { ok: false, reason: 'not-backup' }
  if (typeof data.version !== 'number' || data.version < 1) return { ok: false, reason: 'not-backup' }
  if (data.version > BACKUP_VERSION) return { ok: false, reason: 'newer' }
  const items: Values = {}
  let ignored = 0
  for (const [key, raw] of Object.entries(data.items)) {
    if (!(BACKUP_KEYS as readonly string[]).includes(key)) {
      ignored++
      continue
    }
    const value = sanitize(key as BackupKey, raw)
    if (value === undefined) ignored++
    else {
      items[key as BackupKey] = value
      // Entries a list validator dropped count as ignored too.
      if (Array.isArray(raw) && Array.isArray(value)) ignored += Math.max(0, raw.length - value.length)
    }
  }
  if (Object.keys(items).length === 0) return { ok: false, reason: 'empty' }
  return { ok: true, items, ignored }
}

export function serializeBackup(items: Values, now: Date): string {
  return JSON.stringify({ format: BACKUP_FORMAT, version: BACKUP_VERSION, exported: now.toISOString(), items }, null, 2)
}

/** Keys present in both with different values. */
export function conflictKeys(current: Values, incoming: Values): BackupKey[] {
  return BACKUP_KEYS.filter(
    (k) => k in current && k in incoming && JSON.stringify(current[k]) !== JSON.stringify(incoming[k]),
  )
}

/** What a device without saved preferences holds: the backup of a key it does not list resets to this. */
export function defaults(): Values {
  return {
    theme: 'dark',
    grid: true,
    mode: 'guided',
    'skills.off': [],
    'library.imported': [],
    'library.notes': [],
  }
}

/**
 * Values to save for each import choice. `merge` keeps what is here and adds only what is
 * missing; `replace` makes the backup the whole state: keys it does not hold go back to defaults.
 */
export function plan(current: Values, incoming: Values, mode: 'merge' | 'replace'): Values {
  if (mode === 'replace') return { ...defaults(), ...incoming }
  const out: Values = {}
  for (const k of BACKUP_KEYS) if (k in incoming && !(k in current)) out[k] = incoming[k]
  return out
}

/** Short counts for the import dialog: what a set of values holds. */
export function summarize(values: Values): { skillsOff: number; imported: number; notes: number; settings: number } {
  const len = (k: BackupKey) => (Array.isArray(values[k]) ? (values[k] as unknown[]).length : 0)
  const settings = (['theme', 'grid', 'mode'] as const).filter((k) => k in values).length
  return { skillsOff: len('skills.off'), imported: len('library.imported'), notes: len('library.notes'), settings }
}
