// Library state: the learner's notes (stored with their data, note_list) and imported text
// (kept in this browser or window only). Imported text is untrusted data: it is validated on
// read, shown only as plain text and never sent anywhere.
import { data } from '../../lib/data/app.svelte'
import { IMPORTED_NAME_MAX, IMPORTED_TEXT_MAX, type ImportedText } from '../settings/backup'
import { storage } from '../settings/storage.svelte'

export const IMPORT_MAX_BYTES = IMPORTED_TEXT_MAX
export const IMPORT_MAX_COUNT = 50

export type ImportFailure = 'type' | 'size' | 'unreadable' | 'duplicate' | 'full'

export interface Candidate {
  name: string
  text: string
}

/** Shortens a long file name to the stored maximum, keeping its extension. */
export function shortName(name: string): string {
  if (name.length <= IMPORTED_NAME_MAX) return name
  const ext = /\.(md|txt|pdf)$/i.exec(name)?.[0] ?? ''
  return name.slice(0, IMPORTED_NAME_MAX - 1 - ext.length) + '…' + ext
}

/** Reads a chosen file as UTF-8 text. Returns the failure reason instead of throwing. */
export async function readCandidate(file: File): Promise<Candidate | ImportFailure> {
  if (!/\.(md|txt)$/i.test(file.name)) return 'type'
  if (file.size > IMPORT_MAX_BYTES) return 'size'
  try {
    const bytes = new Uint8Array(await file.arrayBuffer())
    let text = new TextDecoder('utf-8', { fatal: true }).decode(bytes)
    if (text.charCodeAt(0) === 0xfeff) text = text.slice(1)
    if (!text.trim() || text.includes('\u0000')) return 'unreadable'
    return { name: shortName(file.name), text }
  } catch {
    return 'unreadable'
  }
}

class LibraryState {
  imported: ImportedText[] = $state([])
  /** The learner's notes, newest first: about a built-in topic or one of their own. */
  readonly notes = $derived(
    data.notes
      .filter((n) => n.body.trim())
      .map((n) => ({ id: n.id, topic: n.topic, threadId: n.thread_id, text: n.body, updated: n.updated_utc })),
  )

  constructor() {
    this.#load()
    storage.onRestore(() => this.#load())
  }

  #load() {
    const imported = storage.read('library.imported')
    this.imported = Array.isArray(imported) ? (imported as ImportedText[]) : []
  }

  /** The reason this candidate cannot be attached, or null. */
  check(c: Candidate): ImportFailure | null {
    if (this.imported.some((e) => e.text === c.text)) return 'duplicate'
    if (this.imported.length >= IMPORT_MAX_COUNT) return 'full'
    return null
  }

  /** `saved` is false when the browser could not store it (the learner sees the failure toast). */
  attach(c: Candidate): { entry: ImportedText; saved: boolean } {
    const entry: ImportedText = { id: `i-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 8)}`, name: c.name, text: c.text, added: Date.now() }
    this.imported = [...this.imported, entry]
    const saved = storage.save('library.imported', this.imported)
    return { entry, saved }
  }

  remove(id: string) {
    this.imported = this.imported.filter((e) => e.id !== id)
    storage.save('library.imported', this.imported)
  }
}

export const library = new LibraryState()
