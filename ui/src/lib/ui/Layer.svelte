<script lang="ts">
  // Shared modal layer for Dialog (centred confirmation) and Sheet (content: right on wide
  // screens, bottom on phones, D-53). Native <dialog> in the top layer; the page behind is
  // inert. Adds what the platform lacks: animated open/close through motion tokens, a strict
  // focus trap, Escape and Cancel behaving the same, and focus return to the opener.
  import { tick, type Snippet } from 'svelte'
  import { t } from '../i18n'
  import { focusables, restoreFocus, trapTab } from './focus'
  import IconButton from './IconButton.svelte'
  import { afterTransition, nextFrame, takeAtOnce } from './motion'

  interface Props {
    open: boolean
    kind: 'dialog' | 'sheet'
    title: string
    description?: string
    /** Scrim click closes (sheets: yes; confirmations: no). */
    dismissible: boolean
    /** Close button in the header (sheets). */
    closeButton: boolean
    onclose?: () => void
    children?: Snippet
    footer?: Snippet
    /** data-testid of the dialog element. */
    testid?: string
  }

  let { open = $bindable(), kind, title, description, dismissible, closeButton, onclose, children, footer, testid }: Props =
    $props()

  const uid = $props.id()
  let dlg: HTMLDialogElement | undefined = $state()
  let panel: HTMLDivElement | undefined = $state()
  let phase: 'closed' | 'open' | 'closing' = $state('closed')
  let returnTo: Element | null = null

  $effect(() => {
    if (!dlg) return
    if (open && !dlg.open) void show()
    else if (!open && dlg.open && phase !== 'closing') void hide()
  })

  async function show() {
    if (!dlg || !panel) return
    returnTo = document.activeElement
    phase = 'closed'
    dlg.showModal()
    const first =
      panel.querySelector<HTMLElement>('[data-initial-focus]') ??
      focusables(panel).find((el) => !el.matches('[data-layer-close], [role="region"]')) ??
      focusables(panel)[0]
    first?.focus({ preventScroll: true })
    await nextFrame()
    if (open) phase = 'open'
  }

  async function hide() {
    if (!dlg || !panel) return
    const atOnce = takeAtOnce()
    // The panel turns inert below, which would drop focus to the page while the modal is still
    // open: park it on the dialog itself until focus returns to the opener.
    if (panel.contains(document.activeElement)) dlg.focus({ preventScroll: true })
    phase = 'closing'
    // Let the closing state reach the DOM so the wait reads the exit tokens, not the enter ones.
    await tick()
    if (!atOnce) await afterTransition(panel)
    if (open) {
      phase = 'open'
      return
    }
    phase = 'closed'
    dlg.close()
    restoreFocus(returnTo)
    onclose?.()
  }

  function requestClose() {
    open = false
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      e.preventDefault()
      e.stopPropagation()
      requestClose()
    } else if (dlg) trapTab(dlg, e)
  }

  // Closed by the platform (for example a forced close request): keep state in step.
  function onNativeClose() {
    if (phase === 'closed') return
    phase = 'closed'
    open = false
    restoreFocus(returnTo)
    onclose?.()
  }
</script>

<dialog
  bind:this={dlg}
  class="layer {kind}"
  tabindex="-1"
  data-state={phase}
  data-testid={testid}
  aria-labelledby="{uid}-title"
  aria-describedby={description ? `${uid}-desc` : undefined}
  oncancel={(e) => {
    e.preventDefault()
    requestClose()
  }}
  onclose={onNativeClose}
  {onkeydown}
>
  <!-- The scrim is decoration; Escape, Cancel and the close button are the accessible ways out. -->
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div
    class="scrim"
    data-testid="{kind}-scrim"
    aria-hidden="true"
    onclick={() => dismissible && requestClose()}
  ></div>
  <!-- Closing: the panel is inert, so a second click during the exit animation cannot change the
       decision the first one made (double Apply, Cancel after Confirm). -->
  <div class="panel" data-testid="{kind}-panel" bind:this={panel} inert={phase === 'closing'}>
    <header class="head">
      <h2 id="{uid}-title">{title}</h2>
      {#if closeButton}
        <IconButton icon="x" label={t('common.sheet.close')} size="sm" tip={false} data-layer-close onclick={requestClose} />
      {/if}
    </header>
    {#if description}<p class="desc" id="{uid}-desc">{description}</p>{/if}
    {#if children}
      {#if kind === 'sheet'}
        <!-- svelte-ignore a11y_no_noninteractive_tabindex (scrollable region, WCAG 2.1.1) -->
        <div class="body" role="region" aria-labelledby="{uid}-title" tabindex="0">{@render children()}</div>
      {:else}
        <div class="body">{@render children()}</div>
      {/if}
    {/if}
    {#if footer}<footer class="foot">{@render footer()}</footer>{/if}
  </div>
</dialog>

<style>
  .layer {
    position: fixed;
    inset: 0;
    width: 100%;
    height: 100%;
    max-width: none;
    max-height: none;
    margin: 0;
    padding: 0;
    border: 0;
    overflow: hidden;
    background: transparent;
    color: var(--text);
  }

  /* Focus rests on the dialog itself only during the exit animation: no ring around the screen. */
  .layer:focus-visible {
    outline: none;
  }

  .layer::backdrop {
    background: transparent;
  }

  .scrim {
    position: absolute;
    inset: 0;
    background: var(--scrim);
    opacity: 0;
    transition: opacity var(--fade-panel-exit) var(--ease-move);
  }

  [data-state='open'] .scrim {
    opacity: 1;
    transition: opacity var(--fade-panel) var(--ease-out);
  }

  .panel {
    position: absolute;
    display: flex;
    flex-direction: column;
    min-height: 0;
    background: var(--surface);
    box-shadow: var(--shadow-2);
    opacity: 0;
    transition:
      opacity var(--fade-panel-exit) var(--ease-move),
      transform var(--dur-panel-exit) var(--ease-move);
  }

  [data-state='open'] .panel {
    opacity: 1;
    transform: none;
    transition:
      opacity var(--fade-panel) var(--ease-out),
      transform var(--dur-panel) var(--ease-spring);
  }

  .head {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    min-height: 48px;
    padding: var(--space-3) var(--space-3) 0 var(--space-5);
  }

  h2 {
    overflow-wrap: anywhere;
    flex: 1;
    min-width: 0;
    font-size: var(--text-body);
    font-weight: var(--weight-semibold);
    letter-spacing: var(--tracking-h2);
  }

  .desc {
    padding: var(--space-1) var(--space-5) 0;
    color: var(--text-muted);
    font-size: var(--text-small);
  }

  .body {
    min-height: 0;
    padding: var(--space-3) var(--space-5) var(--space-5);
    font-size: var(--text-small);
  }

  .foot {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: var(--space-2);
    padding: var(--space-3) var(--space-5) var(--space-5);
  }

  /* Dialog: centred confirmation. */
  .dialog .panel {
    top: 50%;
    left: 50%;
    width: var(--dialog-w);
    max-height: calc(100dvh - 32px);
    border: var(--border) solid var(--line);
    border-radius: var(--radius-2xl);
    transform: translate(-50%, -50%) scale(0.98);
  }

  .dialog[data-state='open'] .panel {
    transform: translate(-50%, -50%);
  }

  .dialog .body {
    overflow: auto;
  }

  /* Sheet: right side on wide screens. */
  .sheet .panel {
    top: 0;
    right: 0;
    bottom: 0;
    width: var(--sheet-w);
    border-left: var(--border) solid var(--line);
    transform: translateX(24px);
  }

  .sheet[data-state='open'] .panel {
    transform: none;
    transition:
      opacity var(--fade-panel) var(--ease-out),
      transform var(--dur-panel) var(--ease-spring);
  }

  .sheet .body {
    flex: 1;
    overflow: auto;
    overscroll-behavior: contain;
  }

  .sheet .foot {
    border-top: var(--border) solid var(--line);
  }

  .sheet .body:focus-visible {
    outline-offset: -2px;
  }

  /* Sheet: bottom on phones. */
  @media (max-width: 799px) {
    .sheet .panel {
      top: auto;
      left: 0;
      width: 100%;
      max-height: 88dvh;
      border-top: var(--border) solid var(--line);
      border-left: 0;
      border-radius: var(--radius-xl) var(--radius-xl) 0 0;
      transform: translateY(32px);
    }

    .sheet[data-state='open'] .panel {
      transform: none;
    }

    .dialog .foot {
      flex-direction: column-reverse;
      align-items: stretch;
    }
  }

  /* Reduced motion (D-50): a short opacity fade only. The panel never starts offset or scaled, so
     nothing translates or scales while it opens or closes. The dialog keeps its centring offset. */
  @media (prefers-reduced-motion: reduce) {
    .layer.dialog .panel,
    .layer.dialog[data-state] .panel {
      transform: translate(-50%, -50%);
    }

    .layer.sheet .panel,
    .layer.sheet[data-state] .panel {
      transform: none;
    }

    .layer .panel {
      transition: opacity var(--fade-panel-exit) var(--ease-move);
    }

    .layer[data-state='open'] .panel {
      transition: opacity var(--fade-panel) var(--ease-out);
    }
  }
</style>
