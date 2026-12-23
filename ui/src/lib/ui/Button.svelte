<script lang="ts">
  import type { Snippet } from 'svelte'
  import type { HTMLButtonAttributes } from 'svelte/elements'
  import Icon from '../icons/Icon.svelte'
  import type { IconName } from '../icons/icons'

  interface Props extends HTMLButtonAttributes {
    /** primary: the one main action · secondary: outline · ghost: toolbar/nav · quiet: low-emphasis (Hint). */
    variant?: 'primary' | 'secondary' | 'ghost' | 'quiet'
    size?: 'md' | 'sm'
    icon?: IconName
    iconEnd?: IconName
    /** Stretch to the container width (no press scale then, I11). */
    block?: boolean
    children?: Snippet
    element?: HTMLButtonElement
  }

  let {
    variant = 'secondary',
    size = 'md',
    icon,
    iconEnd,
    block = false,
    type = 'button',
    children,
    element = $bindable(),
    class: className = '',
    ...rest
  }: Props = $props()
</script>

<button bind:this={element} {type} class="btn {variant} {size} {className}" class:block {...rest}>
  {#if icon}<Icon name={icon} />{/if}
  {#if children}<span class="label">{@render children()}</span>{/if}
  {#if iconEnd}<Icon name={iconEnd} class="end" />{/if}
</button>

<style>
  .btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    min-height: var(--control-h);
    padding: 0 12px;
    border: var(--border) solid transparent;
    border-radius: var(--radius-md);
    background: transparent;
    color: var(--text);
    font-size: var(--text-nav);
    font-weight: var(--weight-medium);
    line-height: 1.2;
    white-space: nowrap;
    cursor: pointer;
    user-select: none;
    transition:
      background-color var(--dur-fast) var(--ease-out),
      border-color var(--dur-fast) var(--ease-out),
      color var(--dur-fast) var(--ease-out),
      transform var(--dur-fast) var(--ease-out);
  }

  .btn :global(.icon) {
    width: var(--icon);
    height: var(--icon);
  }

  .btn :global(.icon.end) {
    width: var(--icon-sm);
    height: var(--icon-sm);
  }

  .label {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    /* Negative tracking makes the box a hair narrower than its last glyph: leave room for it. */
    padding-inline: 1px;
    margin-inline: -1px;
  }

  .sm {
    min-height: var(--control-h-sm);
    padding: 0 10px;
    font-size: var(--text-meta);
  }

  .primary {
    background: var(--primary);
    color: var(--on-primary);
  }

  .secondary {
    border-color: var(--control-border);
  }

  .ghost {
    color: var(--fg-nav);
  }

  .quiet {
    color: var(--text-muted);
  }

  .block {
    display: flex;
    width: 100%;
  }

  .btn:not(.block):active:not(:disabled) {
    transform: scale(0.98);
  }

  .btn:disabled {
    opacity: 0.45;
    cursor: default;
  }

  @media (hover: hover) {
    .primary:hover:not(:disabled) {
      background: var(--primary-hover);
    }

    .secondary:hover:not(:disabled) {
      border-color: var(--control-border-strong);
      background: var(--hover);
    }

    .ghost:hover:not(:disabled),
    .quiet:hover:not(:disabled) {
      background: var(--hover);
      color: var(--text);
    }
  }
</style>
