// Helpers for the single queued message waiting while a reply runs (stage 4, package 3).
import { t } from '../../lib/i18n'
import { toast } from '../../lib/ui/toast.svelte'
import type { Attachment, LessonThread, QueuedMessage } from './state.svelte'

/** Same 4000-character limit as one chat request (crates/tutor/src/chat.rs). */
const MAX_QUEUE_CHARS = 4000
/** Store limit for a thread's saved draft (crates/store/src/model.rs, webstore.ts). */
export const MAX_SAVED_DRAFT_BYTES = 16 * 1024

const utf8 = new TextEncoder()
const hasPrintable = (text: string) => text.replace(/[^\P{Cc}\n\r\t]/gu, '').trim() !== ''

/** Joins two message parts with a blank line when both have non-whitespace text. */
export function joinQueued(first: string, second: string): string {
  if (!first.trim()) return second
  if (!second.trim()) return first
  return `${first.trimEnd()}\n\n${second.trimStart()}`
}

/** Combined text of the queued message and the composer field. */
export function combinedDraft(queued: QueuedMessage | null, draft: string): string {
  return queued ? joinQueued(queued.text, draft) : draft
}

/** Code-point length of queue + field together, matching MAX_MESSAGE. */
export function combinedLength(queued: QueuedMessage | null, draft: string): number {
  return [...combinedDraft(queued, draft)].length
}

/** Attachment as a normal send takes it: non-empty printable text only. */
export function sendableAttachment(a: Attachment | null): Attachment | null {
  return a && hasPrintable(a.text) ? a : null
}

/** A message carries one attachment: the one that gave way can be taken back. */
export function toastReplaced(undo: () => void): void {
  toast.show(t('lesson.composer.attachmentReplaced'), { action: { label: t('action.undo'), run: undo } })
}

/**
 * Moves the composer's draft (and sendable attachment) into `th.queued`, appending to an
 * existing queued message with a blank line between. Returns false if empty or over the limit.
 */
export function enqueueDraft(th: LessonThread, max = MAX_QUEUE_CHARS): boolean {
  const piece = th.draft.trim()
  if (!piece || combinedLength(th.queued, th.draft) > max) return false
  const next = th.queued ? joinQueued(th.queued.text, piece) : piece
  if ([...next].length > max) return false
  const taken = sendableAttachment(th.attachment)
  const before = th.queued?.attachment
  if (taken && before) {
    toastReplaced(() => {
      if (th.queued) th.queued = { ...th.queued, attachment: before }
      else th.attachment = before
    })
  }
  th.queued = { text: next, attachment: taken ?? th.queued?.attachment ?? null }
  th.draft = ''
  if (taken) th.attachment = null
  return true
}

/** Puts a queued message back into the composer before what is typed now, with its attachment. */
export function restoreQueued(th: LessonThread, item: QueuedMessage): void {
  th.draft = joinQueued(item.text, th.draft)
  if (!item.attachment) return
  if (!th.attachment) th.attachment = item.attachment
  else toastReplaced(() => { th.attachment = item.attachment })
}

/** Cuts `text` on whole code points so its UTF-8 encoding fits in `maxBytes`. */
export function clipBytes(text: string, maxBytes = MAX_SAVED_DRAFT_BYTES): string {
  if (utf8.encode(text).length <= maxBytes) return text
  let bytes = 0
  let out = ''
  for (const ch of text) {
    const n = utf8.encode(ch).length
    if (bytes + n > maxBytes) break
    bytes += n
    out += ch
  }
  return out
}

/** Draft persisted in the store: queue + field joined, within the 16 KB store limit. */
export function savedDraft(th: Pick<LessonThread, 'queued' | 'draft'>): string {
  return clipBytes(combinedDraft(th.queued, th.draft), MAX_SAVED_DRAFT_BYTES)
}
