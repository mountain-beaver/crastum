<script lang="ts">
  // The strip of models: a tab list (roving tabindex, arrows, Home and End) that scrolls sideways
  // inside itself when the eight do not fit, with a button at each end that hides more.
  import { t } from '../../lib/i18n'
  import { AREA_TABS } from '../../lib/router/routes'
  import { Icon } from '../../lib/ui'
  import { prefersReducedMotion } from '../../lib/ui/motion'
  import { MODEL_ICONS, centredScroll, hiddenEdges, stepTab, type ModelId } from './strip'

  interface Props {
    selected: ModelId
    onselect: (id: ModelId) => void
    /** Id of the tab panel the strip controls. */
    panel: string
  }

  let { selected, onselect, panel }: Props = $props()

  const models = $derived(AREA_TABS.lab.map((id) => ({ id, label: t(`lab.tab.${id}`) })))

  let list: HTMLDivElement | undefined = $state()
  const buttons: HTMLButtonElement[] = $state([])
  let edges = $state({ start: false, end: false })

  const behaviour = (smooth: boolean): ScrollBehavior => (smooth && !prefersReducedMotion() ? 'smooth' : 'auto')

  function measure() {
    if (list) edges = hiddenEdges(list.scrollLeft, list.clientWidth, list.scrollWidth)
  }

  /** Scrolls the strip, never the page, so that the chosen model is in view. */
  function reveal(smooth: boolean) {
    const b = buttons[AREA_TABS.lab.indexOf(selected)]
    if (!list || !b) return
    list.scrollTo({ left: centredScroll(b.offsetLeft, b.offsetWidth, list.clientWidth, list.scrollWidth), behavior: behaviour(smooth) })
    measure()
  }

  let shown = false
  $effect(() => {
    void [selected, models]
    reveal(shown)
    shown = true
  })

  // A turned phone, a late font or longer names of another language change what fits.
  $effect(() => {
    if (!list) return
    const ro = new ResizeObserver(() => reveal(false))
    ro.observe(list)
    for (const b of buttons) ro.observe(b)
    return () => ro.disconnect()
  })

  function onkeydown(e: KeyboardEvent, i: number) {
    if (e.altKey || e.ctrlKey || e.metaKey) return
    const next = stepTab(e.key, i, models.length)
    if (next === null) return
    e.preventDefault()
    onselect(models[next].id)
    buttons[next]?.focus({ preventScroll: true })
  }

  const page = (direction: 1 | -1) => list?.scrollBy({ left: direction * list.clientWidth * 0.7, behavior: behaviour(true) })
  // The pressed button goes away at the end of the strip: it never takes the focus with it.
  const keepFocus = (e: MouseEvent) => e.preventDefault()
</script>

<div class="strip">
  <div class="list" class:fade-start={edges.start} class:fade-end={edges.end} role="tablist" aria-label={t('lab.tabs')} bind:this={list} onscroll={measure}>
    {#each models as m, i (m.id)}
      {@const on = m.id === selected}
      <button
        bind:this={buttons[i]}
        type="button"
        role="tab"
        id="lab-tab-{m.id}"
        aria-selected={on}
        aria-controls={panel}
        tabindex={on ? 0 : -1}
        class:on
        onclick={() => onselect(m.id)}
        onkeydown={(e) => onkeydown(e, i)}
      >
        <Icon name={MODEL_ICONS[m.id]} />
        <span>{m.label}</span>
      </button>
    {/each}
  </div>
  <!-- A cue that there is more, and a shortcut for a pointer; the keyboard has the arrows. -->
  {#if edges.start}
    <button type="button" class="more start" tabindex="-1" aria-hidden="true" data-testid="strip-more-start" onmousedown={keepFocus} onclick={() => page(-1)}>
      <Icon name="chevron-left" />
    </button>
  {/if}
  {#if edges.end}
    <button type="button" class="more end" tabindex="-1" aria-hidden="true" data-testid="strip-more-end" onmousedown={keepFocus} onclick={() => page(1)}>
      <Icon name="chevron-right" />
    </button>
  {/if}
</div>

<style>
  .strip {
    position: relative;
    margin-bottom: var(--space-4);
  }

  /* One row: equal shares while they fit, their own width and a sideways scroll when not. */
  .list {
    position: relative;
    display: grid;
    grid-auto-flow: column;
    grid-auto-columns: minmax(min-content, 1fr);
    gap: var(--space-2);
    overflow-x: auto;
    overscroll-behavior-x: contain;
    scroll-snap-type: x proximity;
    scrollbar-width: none;
  }

  .list::-webkit-scrollbar {
    display: none;
  }

  /* What goes on past an edge fades out before the arrow there: a cut name reads as "more". */
  .list.fade-start {
    mask-image: linear-gradient(to right, transparent var(--hit), var(--text) calc(var(--hit) * 2));
  }

  .list.fade-end {
    mask-image: linear-gradient(to left, transparent var(--hit), var(--text) calc(var(--hit) * 2));
  }

  .list.fade-start.fade-end {
    mask-image: linear-gradient(to right, transparent var(--hit), var(--text) calc(var(--hit) * 2), var(--text) calc(100% - var(--hit) * 2), transparent calc(100% - var(--hit)));
  }

  [role='tab'] {
    position: relative;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: var(--space-1);
    min-width: 80px;
    min-height: 64px;
    padding: var(--space-2) var(--space-2) var(--space-3);
    border: 0;
    border-radius: var(--radius-lg);
    background: var(--surface);
    color: var(--text-muted);
    font-size: var(--text-nav);
    font-weight: var(--weight-medium);
    line-height: var(--leading-tight);
    text-align: center;
    scroll-snap-align: center;
    cursor: pointer;
    transition:
      color var(--dur-fast) var(--ease-out),
      background-color var(--dur-fast) var(--ease-out),
      border-color var(--dur-fast) var(--ease-out),
      transform var(--dur-fast) var(--ease-out);
  }

  [role='tab']:focus-visible {
    outline-offset: -3px;
  }

  [role='tab']:active {
    transform: scale(0.98);
  }

  [role='tab'] :global(.icon) {
    flex: none;
    width: 20px;
    height: 20px;
  }

  /* Chosen: a ground and a bar under the name, so colour is not the only sign. */
  [role='tab'].on {
    background: var(--selected);
    color: var(--text-strong);
  }

  [role='tab']::after {
    content: '';
    position: absolute;
    left: 30%;
    right: 30%;
    bottom: 4px;
    height: 3px;
    border-radius: var(--radius-pill);
    background: var(--text-strong);
    opacity: 0;
    transition: opacity var(--dur-fast) var(--ease-out);
  }

  [role='tab'].on::after {
    opacity: 1;
  }

  .more {
    position: absolute;
    top: 0;
    bottom: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    width: 28px;
    padding: 0;
    border: var(--border) solid var(--line-strong);
    border-radius: var(--radius-md);
    background: var(--surface-raised);
    box-shadow: var(--shadow-1);
    color: var(--text);
    cursor: pointer;
  }

  .more.start {
    left: 0;
  }

  .more.end {
    right: 0;
  }

  .more :global(.icon) {
    width: var(--icon);
    height: var(--icon);
  }

  @media (pointer: coarse) {
    .more {
      width: var(--hit);
    }
  }

  @media (hover: hover) {
    [role='tab']:not(.on):hover {
      background: var(--hover);
      color: var(--text);
    }
  }

  /* Landscape phone: the icon stands beside the name and the strip is one touch target tall. */
  @media (max-height: 480px) {
    .strip {
      margin-bottom: var(--space-2);
    }

    [role='tab'] {
      flex-direction: row;
      gap: var(--space-2);
      min-height: var(--hit);
      padding: var(--space-1) var(--space-3) var(--space-2);
      white-space: nowrap;
    }

    [role='tab']::after {
      bottom: 3px;
    }
  }
</style>
