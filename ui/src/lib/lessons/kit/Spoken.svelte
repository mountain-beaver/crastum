<script lang="ts">
  // The state of a model in one sentence for a screen reader, said once the learner pauses.
  let { text }: { text: string } = $props()
  let said = $state('')
  $effect(() => {
    const next = text
    if (!next) return
    const timer = setTimeout(() => (said = next), 700)
    return () => clearTimeout(timer)
  })
</script>

<p class="sr-only" role="status" data-testid="model-said">{said}</p>
