// Edit form of a saved provider: what an unsaved change of kind or address means for its key.
// The host clears a saved key when a provider is saved with another kind or another endpoint
// origin (a key never follows a provider to a new destination), so the form says so before the
// save and keeps "Save key" and "Test" off until the change is saved.
import type { ProviderKind } from '../../lib/bridge/tutor'

export interface SavedProvider {
  kind: ProviderKind
  endpoint: string
  has_key: boolean
}

export interface ProviderDraft {
  kind: ProviderKind
  endpoint: string
}

/** Where requests go: the origin of a URL, or the trimmed text of a program path. */
export function destinationOf(endpoint: string): string {
  const e = endpoint.trim()
  try {
    const u = new URL(e)
    if (u.protocol === 'http:' || u.protocol === 'https:') return u.origin.toLowerCase()
  } catch {
    // Not a URL: a CLI program path, compared as written.
  }
  return e
}

/** Kind or destination differs from the saved provider (an unsaved change). */
export function destinationDirty(saved: SavedProvider | null, draft: ProviderDraft): boolean {
  if (!saved) return false
  return saved.kind !== draft.kind || destinationOf(saved.endpoint) !== destinationOf(draft.endpoint)
}

/** Saving this form clears the provider's saved key. */
export function keyWillClear(saved: SavedProvider | null, draft: ProviderDraft): boolean {
  return !!saved?.has_key && destinationDirty(saved, draft)
}
