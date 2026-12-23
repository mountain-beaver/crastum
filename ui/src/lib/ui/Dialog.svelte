<script lang="ts">
  // Centred confirmation (D-53): a short question and two or three buttons. Escape and Cancel
  // behave the same. Mark the least destructive button with `data-initial-focus`.
  import type { Snippet } from 'svelte'
  import Layer from './Layer.svelte'

  interface Props {
    open: boolean
    title: string
    description?: string
    onclose?: () => void
    children?: Snippet
    /** Buttons, right-aligned (stacked full width on phones). */
    footer?: Snippet
    /** Content dialogs without Cancel (search, pickers): close button and scrim click close it.
     *  Confirmations keep the default: only their buttons and Escape. */
    closable?: boolean
  }

  let { open = $bindable(), title, description, onclose, children, footer, closable = false }: Props = $props()
</script>

<Layer bind:open kind="dialog" {title} {description} {onclose} {children} {footer} dismissible={closable} closeButton={closable} />
