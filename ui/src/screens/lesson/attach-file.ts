// Text excerpts for the composer: pure checks so the rules are testable without a DOM.
// A chosen file is untrusted data: empty or binary text is refused, CRLF becomes LF, and the
// excerpt is clipped to what one chat request carries.
import { MAX_ATTACHMENT, clip } from './chat.svelte'
import type { Attachment } from './state.svelte'

/** Read at most this much of a chosen file: the first page is enough for an excerpt. */
export const FILE_READ_MAX = 1024 * 1024
/** The file name on the attachment chip. */
export const LABEL_MAX = 80
const REPLACEMENT_MAX = 0.05

export interface Excerpt {
  attachment: Attachment | null
  cut: boolean
}

/** The file name without folders, short enough for the chip. */
export function labelOf(name: string): string {
  const base = name.split(/[\\/]/).pop() ?? name
  return [...base.trim()].slice(0, LABEL_MAX).join('')
}

/**
 * The excerpt of a text file, or null when it is empty or looks binary (a NUL character, or
 * more than 5 % U+FFFD replacement characters from a failed decode).
 */
export function excerptOf(name: string, text: string): Excerpt {
  const none: Excerpt = { attachment: null, cut: false }
  const normalized = text.replace(/\r\n?/g, '\n')
  if (!normalized.trim() || normalized.includes('\u0000')) return none
  const chars = [...normalized]
  const bad = chars.filter((c) => c === '\uFFFD').length
  if (bad > chars.length * REPLACEMENT_MAX) return none
  const cut = chars.length > MAX_ATTACHMENT
  const body = cut ? clip(normalized, MAX_ATTACHMENT) : normalized
  return { attachment: { kind: 'excerpt', text: body, label: labelOf(name) }, cut }
}

/** Reads at most the first MiB of a file as UTF-8 text and keeps its excerpt. */
export async function readExcerpt(file: File): Promise<Excerpt> {
  const bytes = await file.slice(0, FILE_READ_MAX).arrayBuffer()
  return excerptOf(file.name, new TextDecoder().decode(bytes))
}
