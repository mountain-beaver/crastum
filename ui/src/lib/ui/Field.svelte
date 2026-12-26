<script lang="ts">
  import type { HTMLInputAttributes } from 'svelte/elements'

  interface Props extends Omit<HTMLInputAttributes, 'value' | 'type'> {
    label: string
    value?: string
    element?: HTMLInputElement
    type?: 'text' | 'date'
    compact?: boolean
  }
  let { label, value = $bindable(''), element = $bindable(), type = 'text', compact, ...rest }: Props = $props()
</script>

<label>
  <span class:sr-only={compact}>{label}</span>
  <input {type} {...rest} bind:this={element} bind:value />
</label>

<style>
  label {
    display: grid;
    gap: 6px;
    min-width: 0;
    color: var(--text-muted);
    font-size: var(--text-nav);
  }
  input {
    width: 100%;
    min-width: 0;
    min-height: max(36px, var(--hit));
    padding: 0 10px;
    color: var(--text-strong);
    background: var(--surface-raised);
    border-radius: var(--radius-md);
    border: var(--border) solid var(--field-border);
  }
  @media (max-width: 649px) {
    input { font-size: 16px; }
  }
</style>
