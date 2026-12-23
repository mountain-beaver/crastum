<script lang="ts">
  // Content dialog (D-53): skill details, plan preview, tutor consent. Right side on screens
  // of 800 px and wider, bottom sheet below. Scrim click, Escape and the close button close it.
  import type { Snippet } from 'svelte'
  import Layer from './Layer.svelte'

  interface Props {
    open: boolean
    title: string
    description?: string
    onclose?: () => void
    children: Snippet
    footer?: Snippet
    /** data-testid of the dialog element. */
    testid?: string
  }

  let { open = $bindable(), title, description, onclose, children, footer, testid }: Props = $props()
</script>

<Layer bind:open kind="sheet" {title} {description} {onclose} {children} {footer} {testid} dismissible={true} closeButton={true} />
