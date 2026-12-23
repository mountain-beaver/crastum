<script lang="ts">
  // Quiet actions under a finished tutor reply: Save to notes, Copy, Info and the optional
  // "Check understanding" slot. The row fades in with opacity only so the reply never shifts;
  // confirmation labels share one grid cell so a button never changes width.
  import { onDestroy, tick } from 'svelte'
  import type { Snippet } from 'svelte'
  import type { ContextSummary } from '../../lib/bridge/chat'
  import { t } from '../../lib/i18n'
  import Icon from '../../lib/icons/Icon.svelte'
  import { toast } from '../../lib/ui/toast.svelte'
  import { infoRows } from './reply-info'

  interface Props {
    /** The reply's Markdown (what Copy and Save take). */
    text: string
    /** Who answered: "label · model", or the offline tutor. */
    label: string
    /** What was sent for the reply; null for the offline tutor (no Info button then). */
    summary: ContextSummary | null
    /** Adds the text to the topic's notes; resolves to false when that failed (it said so itself). */
    onsave: () => Promise<boolean>
    /** Slot for "Check understanding" (Session 5). */
    check?: Snippet
  }

  let { text, label, summary, onsave, check }: Props = $props()

  const uid = $props.id()
  const CONFIRM_MS = 2000

  let alive = true
  let saving = $state(false)
  let saved = $state(false)
  let saveTimer: ReturnType<typeof setTimeout> | undefined
  let copied = $state(false)
  let copyTimer: ReturnType<typeof setTimeout> | undefined

  onDestroy(() => {
    alive = false
    clearTimeout(saveTimer)
    clearTimeout(copyTimer)
  })

  async function onSave() {
    if (saving) return
    saving = true
    saved = false
    clearTimeout(saveTimer)
    let ok = false
    try {
      ok = await onsave()
    } catch {
      // onsave reports its own failure; the button just comes back for another try.
      ok = false
    } finally {
      saving = false
    }
    if (ok && alive) {
      saved = true
      saveTimer = setTimeout(() => (saved = false), CONFIRM_MS)
    }
  }

  async function onCopy() {
    clearTimeout(copyTimer)
    copied = false
    try {
      await navigator.clipboard.writeText(text)
      if (!alive) return
      copied = true
      copyTimer = setTimeout(() => (copied = false), CONFIRM_MS)
    } catch {
      toast.show(t('lesson.rich.copyFailed'), { tone: 'alert' })
    }
  }

  const rows = $derived(summary ? infoRows(summary, label) : [])

  let infoOpen = $state(false)
  let infoPlaced = $state(false)
  let infoLeft = $state(0)
  let infoTop = $state(0)
  let infoRoot: HTMLDivElement | undefined = $state()
  let infoButton: HTMLButtonElement | undefined = $state()
  let infoBox: HTMLDivElement | undefined = $state()

  /** Places the popover above or below the button, whichever has room, inside the window. */
  function place() {
    if (!infoBox || !infoButton) return
    const rect = infoButton.getBoundingClientRect()
    const bw = infoBox.offsetWidth
    const bh = infoBox.offsetHeight
    const vw = document.documentElement.clientWidth
    const vh = document.documentElement.clientHeight
    const gap = 6
    const margin = 8
    const below = vh - rect.bottom - gap - margin
    const above = rect.top - gap - margin
    let x = rect.left
    x = Math.max(margin, Math.min(x, vw - margin - bw))
    let y = below >= bh || below >= above ? rect.bottom + gap : rect.top - gap - bh
    y = Math.max(margin, Math.min(y, vh - margin - bh))
    infoLeft = Math.round(x)
    infoTop = Math.round(y)
  }

  async function openInfo() {
    infoOpen = true
    infoPlaced = false
    await tick()
    if (!infoOpen) return
    place()
    infoPlaced = true
    infoBox?.focus({ preventScroll: true })
  }

  function closeInfo(returnFocus: boolean) {
    if (!infoOpen) return
    infoOpen = false
    infoPlaced = false
    if (returnFocus) infoButton?.focus()
  }

  function toggleInfo() {
    if (infoOpen) closeInfo(false)
    else void openInfo()
  }

  function onInfoKey(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      e.preventDefault()
      e.stopPropagation()
      closeInfo(true)
    } else if (e.key === 'Tab') {
      closeInfo(false)
    }
  }

  // A press elsewhere closes the fixed popover; focus stays where it went. A scroll or a resize
  // moves it with its button (the feed also scrolls by itself while it follows a reply), and
  // closes it only when the button leaves the view.
  $effect(() => {
    if (!infoOpen) return
    const onpress = (e: PointerEvent) => {
      const node = e.target as Node
      if (infoRoot?.contains(node)) return
      closeInfo(false)
    }
    const onview = (e: Event) => {
      // The popover itself may scroll.
      if (e.target instanceof Node && infoBox?.contains(e.target)) return
      const button = infoButton?.getBoundingClientRect()
      const view = e.target instanceof Element && infoRoot && e.target.contains(infoRoot) ? e.target.getBoundingClientRect() : null
      const top = view?.top ?? 0
      const bottom = view?.bottom ?? document.documentElement.clientHeight
      if (!button || button.bottom < top || button.top > bottom) closeInfo(false)
      else place()
    }
    document.addEventListener('pointerdown', onpress, true)
    window.addEventListener('resize', onview)
    window.addEventListener('scroll', onview, true)
    return () => {
      document.removeEventListener('pointerdown', onpress, true)
      window.removeEventListener('resize', onview)
      window.removeEventListener('scroll', onview, true)
    }
  })
</script>

<div class="actions" role="group" aria-label={t('lesson.actions.label')} data-testid="message-actions">
  <button type="button" class="action" data-testid="message-save" disabled={saving} onclick={onSave}>
    <Icon name={saved ? 'check' : 'bookmark'} />
    <span class="swap">
      <span class:hide={saved} aria-hidden={saved ? 'true' : undefined}>{t('lesson.actions.save')}</span>
      <span class:hide={!saved} aria-hidden={!saved ? 'true' : undefined}>{t('lesson.actions.saved')}</span>
    </span>
  </button>

  <button type="button" class="action" data-testid="message-copy" onclick={onCopy}>
    <Icon name={copied ? 'check' : 'copy'} />
    <span class="swap">
      <span class:hide={copied} aria-hidden={copied ? 'true' : undefined}>{t('lesson.actions.copy')}</span>
      <span class:hide={!copied} aria-hidden={!copied ? 'true' : undefined}>{t('lesson.actions.copied')}</span>
    </span>
  </button>

  {#if summary}
    <div class="info-wrap" bind:this={infoRoot}>
      <button
        bind:this={infoButton}
        type="button"
        class="action"
        data-testid="message-info"
        aria-haspopup="dialog"
        aria-expanded={infoOpen}
        aria-controls={infoOpen ? `${uid}-info` : undefined}
        onclick={toggleInfo}
        onkeydown={onInfoKey}
      >
        <Icon name="info" />
        <span>{t('lesson.actions.info')}</span>
      </button>

      {#if infoOpen}
        <div
          bind:this={infoBox}
          class="info"
          class:placed={infoPlaced}
          id="{uid}-info"
          role="dialog"
          aria-label={t('lesson.actions.infoTitle')}
          tabindex="-1"
          style:left="{infoLeft}px"
          style:top="{infoTop}px"
          onkeydown={onInfoKey}
        >
          <dl class="rows">
            {#each rows as row (row.key)}
              <div class="row">
                <dt>{row.label}</dt>
                <dd>
                  {#if row.key === 'sent'}
                    <ul class="sent">
                      {#each row.values as value, i (i)}
                        <li>{value}</li>
                      {/each}
                    </ul>
                  {:else}
                    {row.values[0]}
                  {/if}
                </dd>
              </div>
            {/each}
          </dl>
        </div>
      {/if}
    </div>
  {/if}

  {#if check}{@render check()}{/if}
</div>

<style>
  .actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-1);
    /* The first icon stands on the text's edge. */
    margin-left: calc(-1 * var(--space-2));
    animation: actions-in var(--fade-base) var(--ease-out);
  }

  @keyframes actions-in {
    from {
      opacity: 0;
    }
  }

  .action {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: var(--control-h-sm);
    padding: 0 var(--space-2);
    border: var(--border) solid transparent;
    border-radius: var(--radius-md);
    background: transparent;
    color: var(--text-muted);
    font-size: var(--text-meta);
    font-weight: var(--weight-medium);
    line-height: 1.2;
    white-space: nowrap;
    cursor: pointer;
    transition:
      background-color var(--dur-fast) var(--ease-out),
      border-color var(--dur-fast) var(--ease-out),
      color var(--dur-fast) var(--ease-out),
      transform var(--dur-fast) var(--ease-out);
  }

  .action :global(.icon) {
    flex: none;
    width: var(--icon-sm);
    height: var(--icon-sm);
  }

  .action:active:not(:disabled) {
    transform: scale(0.98);
  }

  .action:disabled {
    opacity: 0.45;
    cursor: default;
  }

  /* Both labels share one grid cell: the wider one keeps the button width fixed while swapping. */
  .swap {
    display: inline-grid;
    align-items: center;
  }

  .swap > span {
    grid-area: 1 / 1;
    white-space: nowrap;
  }

  .swap > .hide {
    visibility: hidden;
  }

  .info-wrap {
    position: relative;
    display: inline-flex;
  }

  .info {
    position: fixed;
    z-index: var(--z-tooltip);
    width: max-content;
    max-width: min(320px, calc(100vw - 32px));
    max-height: calc(100vh - 16px);
    overflow-y: auto;
    padding: var(--space-3);
    border: var(--border) solid var(--line-strong);
    border-radius: var(--radius-md);
    background: var(--surface-raised);
    box-shadow: var(--shadow-2);
    opacity: 0;
  }

  .info.placed {
    opacity: 1;
    animation: info-in var(--dur-panel) var(--ease-spring);
  }

  @keyframes info-in {
    from {
      opacity: 0;
      transform: scale(0.97);
    }
    to {
      opacity: 1;
      transform: scale(1);
    }
  }

  @keyframes info-fade {
    from {
      opacity: 0;
    }
    to {
      opacity: 1;
    }
  }

  /* Reduced motion: keep the short fade, drop the scale. */
  @media (prefers-reduced-motion: reduce) {
    .info.placed {
      animation: info-fade var(--fade-panel) var(--ease-out);
    }
  }

  .rows {
    display: grid;
    gap: var(--space-2);
    margin: 0;
  }

  .row {
    display: grid;
    grid-template-columns: minmax(84px, auto) 1fr;
    gap: var(--space-3);
    align-items: baseline;
  }

  .row dt {
    color: var(--text-muted);
    font-size: var(--text-meta);
    line-height: 1.4;
  }

  .row dd {
    min-width: 0;
    margin: 0;
    color: var(--text);
    font-size: var(--text-meta);
    line-height: 1.4;
    overflow-wrap: anywhere;
  }

  .sent {
    display: grid;
    gap: 2px;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .sent li {
    position: relative;
    padding-left: 10px;
  }

  .sent li::before {
    content: '';
    position: absolute;
    top: 0.65em;
    left: 0;
    width: 3px;
    height: 3px;
    border-radius: var(--radius-pill);
    background: var(--text-muted);
  }

  @media (hover: hover) {
    .action:hover:not(:disabled) {
      border-color: var(--control-border);
      background: var(--hover);
      color: var(--text);
    }
  }

  @media (pointer: coarse) {
    .action {
      height: var(--hit);
      padding: 0 10px;
    }
  }
</style>
