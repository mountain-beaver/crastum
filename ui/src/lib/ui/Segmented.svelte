<script lang="ts" generics="V extends string">
  import Icon from '../icons/Icon.svelte'
  import type { IconName } from '../icons/icons'

  interface Option {
    value: V
    label: string
    icon?: IconName
  }

  interface Props {
    options: Option[]
    value: V
    /** Group name (accessible name of the radiogroup or group). */
    label: string
    /**
     * radio: one choice of a setting (role=radiogroup, arrow keys, one tab stop).
     * pressed: toggle buttons that show their state with aria-pressed (D19, I21).
     */
    mode?: 'radio' | 'pressed'
    onchange?: (value: V) => void
    size?: 'md' | 'sm'
  }

  let { options, value = $bindable(), label, mode = 'radio', onchange, size = 'md' }: Props = $props()
  let buttons: HTMLButtonElement[] = $state([])

  function select(v: V, focus = false) {
    if (v !== value) {
      value = v
      onchange?.(v)
    }
    if (focus) buttons[options.findIndex((o) => o.value === v)]?.focus()
  }

  function onkeydown(e: KeyboardEvent, i: number) {
    if (mode !== 'radio') return
    const last = options.length - 1
    const next =
      e.key === 'ArrowRight' || e.key === 'ArrowDown'
        ? (i === last ? 0 : i + 1)
        : e.key === 'ArrowLeft' || e.key === 'ArrowUp'
          ? (i === 0 ? last : i - 1)
          : e.key === 'Home'
            ? 0
            : e.key === 'End'
              ? last
              : -1
    if (next < 0) return
    e.preventDefault()
    select(options[next].value, true)
  }
</script>

<div class="segmented {size}" role={mode === 'radio' ? 'radiogroup' : 'group'} aria-label={label}>
  {#each options as o, i (o.value)}
    {@const on = o.value === value}
    {#if mode === 'radio'}
      <button
        bind:this={buttons[i]}
        type="button"
        role="radio"
        aria-checked={on}
        tabindex={on ? 0 : -1}
        class:on
        onclick={() => select(o.value)}
        onkeydown={(e) => onkeydown(e, i)}
      >
        {#if o.icon}<Icon name={o.icon} />{/if}{o.label}
      </button>
    {:else}
      <button bind:this={buttons[i]} type="button" aria-pressed={on} class:on onclick={() => select(o.value)}>
        {#if o.icon}<Icon name={o.icon} />{/if}{o.label}
      </button>
    {/if}
  {/each}
</div>

<style>
  .segmented {
    display: inline-flex;
    gap: 2px;
    padding: 2px;
    border: var(--border) solid transparent;
    border-radius: var(--radius-md);
    background: var(--surface-raised);
  }

  button {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    min-height: calc(var(--control-h) - 6px);
    padding: 0 12px;
    border: 0;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--text-muted);
    font-size: var(--text-nav);
    font-weight: var(--weight-medium);
    white-space: nowrap;
    cursor: pointer;
    transition:
      background-color var(--dur-fast) var(--ease-out),
      color var(--dur-fast) var(--ease-out);
  }

  button :global(.icon) {
    width: var(--icon-sm);
    height: var(--icon-sm);
  }

  .sm button {
    padding: 0 10px;
    font-size: var(--text-meta);
  }

  /* Selected: filled surface plus full-strength text, so state never relies on colour alone. */
  .on {
    background: var(--selected);
    box-shadow: var(--selection-shadow);
    color: var(--text-strong);
    font-weight: var(--weight-semibold);
  }

  @media (pointer: coarse), (max-width: 649px) {
    button {
      min-height: var(--hit);
    }
  }

  @media (hover: hover) {
    button:not(.on):hover {
      background: var(--hover);
      color: var(--text);
    }
  }
</style>
