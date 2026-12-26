<script lang="ts">
  import type { HTMLButtonAttributes } from 'svelte/elements'
  import Icon from '../icons/Icon.svelte'
  import type { IconName } from '../icons/icons'
  import { tooltip } from './tooltip'

  interface Props extends HTMLButtonAttributes {
    icon: IconName
    /** Accessible name, also shown as the tooltip. Required: icon-only buttons need a name. */
    label: string
    /** Shortcut shown in the tooltip, e.g. "Ctrl B" (labelled control for a shortcut, I22). */
    shortcut?: string
    /** Value for aria-keyshortcuts, e.g. "Control+B Meta+B". */
    keyshortcuts?: string
    pressed?: boolean
    size?: 'md' | 'sm'
    /** Tooltip on hover and focus (default on). */
    tip?: boolean
    element?: HTMLButtonElement
  }

  let {
    icon,
    label,
    shortcut,
    keyshortcuts,
    pressed,
    size = 'md',
    tip = true,
    type = 'button',
    element = $bindable(),
    class: className = '',
    ...rest
  }: Props = $props()

  const tipText = $derived(shortcut ? `${label} · ${shortcut}` : label)
  const noTip = () => () => {}
</script>

<button
  bind:this={element}
  {type}
  class="icon-btn {size} {className}"
  aria-label={label}
  aria-pressed={pressed}
  aria-keyshortcuts={keyshortcuts}
  {@attach tip ? tooltip(tipText) : noTip()}
  {...rest}
>
  <Icon name={icon} />
</button>

<style>
  .icon-btn {
    display: inline-grid;
    place-items: center;
    flex: none;
    width: var(--hit);
    height: var(--hit);
    padding: 0;
    border: 0;
    border-radius: var(--radius-md);
    background: transparent;
    color: var(--text-muted);
    cursor: pointer;
    transition:
      background-color var(--dur-fast) var(--ease-out),
      color var(--dur-fast) var(--ease-out),
      transform var(--dur-fast) var(--ease-out);
  }

  .sm {
    width: 28px;
    height: 28px;
  }

  @media (pointer: coarse), (max-width: 649px) {
    .sm {
      width: var(--hit);
      height: var(--hit);
    }
  }

  .icon-btn[aria-pressed='true'] {
    background: var(--selected);
    color: var(--text);
  }

  .icon-btn:active:not(:disabled) {
    transform: scale(0.98);
  }

  .icon-btn:disabled {
    opacity: 0.45;
    cursor: default;
  }

  @media (hover: hover) {
    .icon-btn:hover:not(:disabled) {
      background: var(--hover);
      color: var(--text);
    }
  }
</style>
