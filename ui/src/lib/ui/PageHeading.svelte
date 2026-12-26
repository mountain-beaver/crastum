<script lang="ts">
  // The page's single h1. After a route change (not a tab switch) it receives focus, so screen
  // readers announce the new page and Tab continues from it (B4, I8). Use once per screen.
  import { router } from '../router/router.svelte'

  interface Props {
    text: string
    /** Visually hidden (the lesson shows its title in the header). */
    hidden?: boolean
    class?: string
  }

  let { text, hidden = false, class: className = '' }: Props = $props()
  let h1: HTMLHeadingElement | undefined = $state()

  $effect(() => {
    const token = router.focusToken
    if (!h1 || token === router.focusHandled) return
    router.focusHandled = token
    h1.focus({ preventScroll: true })
  })
</script>

<h1 bind:this={h1} tabindex="-1" data-page-heading class="{className}" class:sr-only={hidden}>{text}</h1>

<style>
  h1 { overflow-wrap: anywhere; }
</style>
