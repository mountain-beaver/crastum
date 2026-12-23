<script lang="ts">
  // A 6 px state mark with its words for screen readers: colour is never the only signal there.
  interface Props {
    tone: 'good' | 'warning'
    label: string
  }

  let { tone, label }: Props = $props()
</script>

<span class="dot {tone}" data-tone={tone} aria-hidden="true"></span>
<span class="sr-only">{label}</span>

<style>
  .dot {
    display: inline-block;
    flex: none;
    width: 6px;
    height: 6px;
    border-radius: 50%;
  }

  .good {
    background: var(--success);
  }

  .warning {
    background: var(--warning);
  }
</style>
