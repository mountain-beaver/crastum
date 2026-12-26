// Right-hand header actions of the current screen (for example Notes, Attempts and More on the
// lesson). A screen registers a snippet while it is mounted:
//
//   import { useHeaderActions } from '../../shell/header-actions.svelte'
//   useHeaderActions(actions)   // actions is a {#snippet actions()}...{/snippet} in the screen
//
import type { Snippet } from 'svelte'

export const headerActions: { snippet: Snippet | null; replace: Snippet | null } = $state({
  snippet: null,
  replace: null,
})

/** Call during component initialisation. Clears the slot when the screen unmounts. */
export function useHeaderActions(snippet: Snippet) {
  $effect(() => {
    headerActions.snippet = snippet
    return () => {
      if (headerActions.snippet === snippet) headerActions.snippet = null
    }
  })
}

/** Replaces the header bar while `active()` is true (for example Find in topic). */
export function useHeaderReplace(snippet: Snippet, active: () => boolean) {
  $effect(() => {
    if (!active()) {
      if (headerActions.replace === snippet) headerActions.replace = null
      return
    }
    headerActions.replace = snippet
    return () => {
      if (headerActions.replace === snippet) headerActions.replace = null
    }
  })
}
