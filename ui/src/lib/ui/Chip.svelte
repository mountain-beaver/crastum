<script lang="ts">
  import type { Snippet } from 'svelte'
  import type { HTMLButtonAttributes } from 'svelte/elements'
  import { t } from '../i18n'
  import Icon from '../icons/Icon.svelte'
  import type { IconName } from '../icons/icons'

  interface Props extends HTMLButtonAttributes {
    /** Answer state shown with a glyph and colour (D-52); `selected` for filter chips. */
    state?: 'idle' | 'selected' | 'correct' | 'wrong'
    icon?: IconName
    /** Toggle chip (filters): exposes `selected` as aria-pressed. */
    toggle?: boolean
    children: Snippet
    element?: HTMLButtonElement
  }

  let { state = 'idle', icon, toggle = false, type = 'button', children, element = $bindable(), class: className = '', ...rest }: Props = $props()
  const glyph = $derived<IconName | undefined>(state === 'correct' ? 'check' : state === 'wrong' ? 'x' : icon)
</script>

<button
  bind:this={element}
  {type}
  class="chip {state} {className}"
  aria-pressed={toggle ? state === 'selected' : undefined}
  {...rest}
>
  {#if glyph}<Icon name={glyph} />{/if}
  <span>{@render children()}</span>
  {#if state === 'correct' || state === 'wrong'}<span class="sr-only">{t(`common.answer.${state}`)}</span>{/if}
</button>

<style>
  .chip {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    min-height: var(--control-h);
    padding: 0 12px;
    border: var(--border) solid var(--control-border);
    border-radius: var(--radius-md);
    background: transparent;
    color: var(--text);
    font-size: var(--text-nav);
    font-variant-numeric: tabular-nums;
    cursor: pointer;
    transition:
      background-color var(--dur-fast) var(--ease-out),
      border-color var(--dur-fast) var(--ease-out),
      color var(--dur-fast) var(--ease-out),
      transform var(--dur-fast) var(--ease-out);
  }

  .chip :global(.icon) {
    width: var(--icon-sm);
    height: var(--icon-sm);
  }

  .chip:active:not(:disabled) {
    transform: scale(0.98);
  }

  .selected {
    border-color: var(--accent);
    background: var(--accent-soft);
  }

  .correct {
    border-color: var(--success);
    color: var(--success);
  }

  .wrong {
    border-color: var(--danger);
    color: var(--danger);
  }

  .chip:disabled {
    cursor: default;
  }

  @media (hover: hover) {
    .chip:hover:not(:disabled) {
      background: var(--hover);
      border-color: var(--control-border-strong);
    }
  }
</style>
