<script lang="ts">
  // Back to the end of the conversation, shown only when the learner left the end.
  import { t } from '../../lib/i18n'
  import { Icon, tooltip } from '../../lib/ui'

  interface Props {
    visible: boolean
    onclick: () => void
  }

  let { visible, onclick }: Props = $props()
  let button: HTMLButtonElement | undefined = $state()
  let wasVisible = false

  // Hiding the focused button must not drop focus on the page body.
  $effect(() => {
    if (wasVisible && !visible && button && document.activeElement === button) {
      document.querySelector<HTMLElement>('[data-testid="composer-input"]')?.focus({ preventScroll: true })
    }
    wasVisible = visible
  })
</script>

<button
  bind:this={button}
  type="button"
  class="jump-latest"
  class:show={visible}
  inert={!visible}
  tabindex={visible ? 0 : -1}
  aria-hidden={!visible}
  aria-label={t('lesson.chat.latest')}
  data-testid="jump-latest"
  {@attach tooltip(t('lesson.chat.latest'))}
  onclick={() => {
    if (visible) onclick()
  }}
>
  <Icon name="chevron-down" />
</button>

<style>
  .jump-latest {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 12px;
    display: inline-grid;
    place-items: center;
    width: 32px;
    height: 32px;
    margin-inline: auto;
    padding: 0;
    border: var(--border) solid var(--line);
    border-radius: var(--radius-pill);
    background: var(--surface-raised);
    color: var(--text);
    box-shadow: var(--shadow-2);
    cursor: pointer;
    opacity: 0;
    transform: translateY(6px);
    pointer-events: none;
    transition:
      opacity var(--fade-base) var(--ease-out),
      transform var(--dur-base) var(--ease-out),
      background-color var(--dur-fast) var(--ease-out),
      border-color var(--dur-fast) var(--ease-out);
  }

  .jump-latest.show {
    opacity: 1;
    transform: translateY(0);
    pointer-events: auto;
  }

  .jump-latest :global(.icon) {
    width: var(--icon);
    height: var(--icon);
  }

  .jump-latest:focus-visible {
    outline: var(--focus-width) solid var(--focus-ring);
    outline-offset: var(--focus-offset);
  }

  @media (hover: hover) {
    .jump-latest.show:hover {
      border-color: var(--control-border-strong);
      background: var(--hover);
    }
  }

  /* It only fades: nothing slides under reduced motion. */
  @media (prefers-reduced-motion: reduce) {
    .jump-latest,
    .jump-latest.show {
      transform: none;
    }
  }

  @media (pointer: coarse) {
    .jump-latest {
      width: var(--hit);
      height: var(--hit);
    }
  }
</style>
