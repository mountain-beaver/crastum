// Right-hand header actions of the current screen (for example Notes, Attempts and More on the
// lesson). A screen registers a snippet while it is mounted:
//
//   import { useHeaderActions } from '../../shell/header-actions.svelte'
//   useHeaderActions(actions)   // actions is a {#snippet actions()}...{/snippet} in the screen
//
import type { Snippet } from 'svelte'

export const headerActions: { snippet: Snippet | null } = $state({ snippet: null })

/** Call during component initialisation. Clears the slot when the screen unmounts. */
export function useHeaderActions(snippet: Snippet) {
  $effect(() => {
    headerActions.snippet = snippet
    return () => {
      if (headerActions.snippet === snippet) headerActions.snippet = null
    }
  })
}
