// Folded sections of the sidebar topics: the whole Built-in section and each subject group.
// Stored under one key as a list of ids; unknown or malformed values are ignored.

/** Known fold ids in the stored value, without duplicates, in stored order. */
export function readFolds(stored: unknown, known: readonly string[]): string[] {
  if (!Array.isArray(stored)) return []
  const allowed = new Set(known)
  const out: string[] = []
  for (const value of stored) {
    if (typeof value === 'string' && allowed.has(value) && !out.includes(value)) out.push(value)
  }
  return out
}

/** A new list with `id` removed when folded, added at the end when open. */
export function toggleFold(folds: readonly string[], id: string): string[] {
  return folds.includes(id) ? folds.filter((x) => x !== id) : [...folds, id]
}
