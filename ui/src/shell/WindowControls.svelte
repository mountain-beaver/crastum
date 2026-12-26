<script module lang="ts">
  /** When the cross last closed Settings (ms). The cross of the app then stands in its place. */
  let settingsClosed = -Infinity
  /** A double click on the cross means Settings, not the app. */
  const DOUBLE_CLICK_MS = 700
</script>

<script lang="ts">
  // Minimize, maximize and close of a window without a system title bar. They stay out of the Tab
  // order, as the system's own: the window manager has keys for them.
  import { getCurrentWindow } from '@tauri-apps/api/window'
  import { t } from '../lib/i18n'

  interface Props {
    /** What the cross does instead of closing the window (Settings are open over the app). */
    onclose?: () => void
  }

  let { onclose }: Props = $props()

  const frame = getCurrentWindow()
  let maximized = $state(false)

  function close() {
    if (onclose) {
      settingsClosed = performance.now()
      onclose()
    } else if (performance.now() - settingsClosed > DOUBLE_CLICK_MS) void frame.close()
  }

  // A window that is closing no longer answers: nothing to do about it.
  const read = () => void frame.isMaximized().then((v) => (maximized = v), () => {})
  $effect(read)
</script>

<svelte:window onresize={read} />

<div class="controls" role="group" aria-label={t('shell.window.label')} data-testid="window-controls">
  <button type="button" tabindex="-1" aria-label={t('shell.window.minimize')} onclick={() => void frame.minimize()}>
    <svg viewBox="0 0 12 12" aria-hidden="true"><path d="M2 6h8" /></svg>
  </button>
  <button type="button" tabindex="-1" aria-label={t(maximized ? 'shell.window.restore' : 'shell.window.maximize')} onclick={() => void frame.toggleMaximize()}>
    <svg viewBox="0 0 12 12" aria-hidden="true">
      {#if maximized}
        <rect x="1.5" y="3.5" width="7" height="7" rx="1.5" /><path d="M4 1.5h5A1.5 1.5 0 0 1 10.5 3v5" />
      {:else}
        <rect x="2" y="2" width="8" height="8" rx="1.75" />
      {/if}
    </svg>
  </button>
  <button type="button" tabindex="-1" class="close" aria-label={t(onclose ? 'shell.window.closeSettings' : 'shell.window.close')} onclick={close}>
    <svg viewBox="0 0 12 12" aria-hidden="true"><path d="m2.5 2.5 7 7m0-7-7 7" /></svg>
  </button>
</div>

<style>
  .controls {
    display: flex;
    flex: none;
    align-items: center;
    gap: 2px;
    margin-left: 4px;
  }

  .controls::before {
    width: 1px;
    height: 16px;
    margin-right: 6px;
    background: var(--line-strong);
    content: '';
  }

  button {
    display: grid;
    place-items: center;
    width: 34px;
    height: 30px;
    padding: 0;
    border: 0;
    border-radius: var(--radius-md);
    background: transparent;
    color: var(--text-muted);
    cursor: default;
    transition:
      background-color var(--dur-fast) var(--ease-out),
      color var(--dur-fast) var(--ease-out);
  }

  svg {
    width: 12px;
    height: 12px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.2;
    stroke-linecap: round;
    stroke-linejoin: round;
  }

  button:active {
    background: var(--surface-raised);
  }

  @media (hover: hover) {
    button:hover {
      background: var(--hover);
      color: var(--text-strong);
    }

    /* The one colour every system gives to closing. */
    .close:hover {
      background: var(--window-close);
      color: var(--on-window-close);
    }
  }
</style>
