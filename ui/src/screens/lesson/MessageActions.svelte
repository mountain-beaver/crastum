<script lang="ts">
  // Quiet actions under a finished tutor reply: Save to notes, Copy, Info and the optional
  // "Check understanding" slot. The row fades in with opacity only so the reply never shifts;
  // icon buttons keep their size while confirming an action.
  import { onDestroy, tick } from 'svelte'
  import type { Snippet } from 'svelte'
  import type { ContextSummary } from '../../lib/bridge/chat'
  import { t } from '../../lib/i18n'
  import { IconButton } from '../../lib/ui'
  import { toast } from '../../lib/ui/toast.svelte'
  import ContextRows from './ContextRows.svelte'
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
    repeat?: () => void
    suggestions?: Snippet
  }

  let { text, label, summary, onsave, check, repeat, suggestions }: Props = $props()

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
  <IconButton icon={copied ? 'check' : 'copy'} label={t(copied ? 'lesson.actions.copied' : 'lesson.actions.copy')} data-testid="message-copy" onclick={onCopy} />
  <IconButton icon={saved ? 'check' : 'bookmark'} label={t(saved ? 'lesson.actions.saved' : 'lesson.actions.save')} data-testid="message-save" disabled={saving} onclick={onSave} />
  {#if repeat}
    <IconButton icon="rotate-ccw" label={t('lesson.actions.repeat')} data-testid="message-repeat" onclick={repeat} />
  {/if}

  {#if summary}
    <div class="info-wrap" bind:this={infoRoot}>
      <IconButton
        bind:element={infoButton}
        icon="info"
        label={t('lesson.actions.info')}
        type="button"
        data-testid="message-info"
        aria-haspopup="dialog"
        aria-expanded={infoOpen}
        aria-controls={infoOpen ? `${uid}-info` : undefined}
        onclick={toggleInfo}
        onkeydown={onInfoKey}
      />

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
          <ContextRows {rows} />
        </div>
      {/if}
    </div>
  {/if}

  {@render check?.()}
  {@render suggestions?.()}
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

  .info-wrap {
    position: relative;
    display: inline-flex;
  }

  .info {
    position: fixed;
    z-index: var(--z-tooltip);
    width: 26rem;
    max-width: calc(100vw - 24px);
    max-height: calc(100vh - 16px);
    overflow-y: auto;
    padding: var(--space-3);
    border: var(--border) solid var(--line);
    border-radius: var(--radius-md);
    background: var(--surface-raised);
    box-shadow: var(--shadow-2);
    outline: none;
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

</style>
