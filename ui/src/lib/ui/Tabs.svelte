<script lang="ts">
  import type { Snippet } from 'svelte'

  interface Tab {
    id: string
    label: string
  }

  interface Props {
    tabs: Tab[]
    selected: string
    /** Accessible name of the tab list. */
    label: string
    onselect: (id: string) => void
    /** Unique prefix for element ids (one Tabs per page: the area name). */
    idPrefix: string
    /** The selected tab's panel. */
    children: Snippet
  }

  let { tabs, selected, label, onselect, idPrefix, children }: Props = $props()

  let list: HTMLDivElement | undefined = $state()
  let buttons: HTMLButtonElement[] = $state([])
  let indicator = $state({ x: 0, w: 0, ready: false, animate: false })

  const tabId = (id: string) => `${idPrefix}-tab-${id}`
  const panelId = $derived(`${idPrefix}-panel`)

  function choose(id: string, focus: boolean) {
    if (id !== selected) onselect(id)
    if (focus) buttons[tabs.findIndex((t) => t.id === id)]?.focus()
  }

  function onkeydown(e: KeyboardEvent, i: number) {
    const last = tabs.length - 1
    const next =
      e.key === 'ArrowRight' ? (i === last ? 0 : i + 1) : e.key === 'ArrowLeft' ? (i === 0 ? last : i - 1) : e.key === 'Home' ? 0 : e.key === 'End' ? last : -1
    if (next < 0) return
    e.preventDefault()
    choose(tabs[next].id, true)
  }

  // Sliding indicator (I20): transform only. Measured after layout and on resize.
  function measure(animate: boolean) {
    const i = tabs.findIndex((t) => t.id === selected)
    const b = buttons[i]
    if (!b || !list) return
    indicator = { x: b.offsetLeft, w: b.offsetWidth, ready: true, animate }
    b.scrollIntoView?.({ block: 'nearest', inline: 'nearest' })
  }

  let measuredFor: string | null = null
  $effect(() => {
    const current = selected
    measure(measuredFor !== null && measuredFor !== current)
    measuredFor = current
  })

  $effect(() => {
    if (!list) return
    const ro = new ResizeObserver(() => measure(false))
    ro.observe(list)
    for (const b of buttons) if (b) ro.observe(b)
    return () => ro.disconnect()
  })
</script>

<div class="tabs">
  <div class="list" role="tablist" aria-label={label} bind:this={list}>
    {#each tabs as tab, i (tab.id)}
      {@const on = tab.id === selected}
      <button
        bind:this={buttons[i]}
        type="button"
        role="tab"
        id={tabId(tab.id)}
        aria-selected={on}
        aria-controls={panelId}
        tabindex={on ? 0 : -1}
        class:on
        onclick={() => choose(tab.id, false)}
        onkeydown={(e) => onkeydown(e, i)}
      >
        {tab.label}
      </button>
    {/each}
    <span
      class="indicator"
      class:ready={indicator.ready}
      class:animate={indicator.animate}
      aria-hidden="true"
      style:transform="translateX({indicator.x}px) scaleX({indicator.w})"
    ></span>
  </div>
  <div class="panel" role="tabpanel" id={panelId} aria-labelledby={tabId(selected)}>
    {@render children()}
  </div>
</div>

<style>
  .list {
    position: relative;
    display: flex;
    gap: var(--space-1);
    overflow-x: auto;
    scrollbar-width: none;
    border-bottom: var(--border) solid var(--line);
    margin-bottom: var(--space-6);
  }

  .list::-webkit-scrollbar {
    display: none;
  }

  button {
    position: relative;
    flex: none;
    min-height: 40px;
    padding: 0 10px;
    border: 0;
    border-radius: var(--radius-sm) var(--radius-sm) 0 0;
    background: transparent;
    color: var(--text-muted);
    font-size: var(--text-small);
    font-weight: var(--weight-regular);
    white-space: nowrap;
    cursor: pointer;
    transition: color var(--dur-fast) var(--ease-out);
  }

  button:focus-visible {
    outline-offset: -2px;
  }

  .on {
    color: var(--text);
  }

  /* A 1 px wide bar scaled to the tab width, so only transform animates. */
  .indicator {
    position: absolute;
    left: 0;
    bottom: 0;
    width: 1px;
    height: 2px;
    background: var(--text-strong);
    transform-origin: left center;
    opacity: 0;
  }

  .indicator.ready {
    opacity: 1;
  }

  .indicator.animate {
    transition: transform var(--dur-base) var(--ease-out);
  }

  .panel:focus-visible {
    outline-offset: 4px;
  }

  @media (pointer: coarse), (max-width: 649px) {
    button {
      min-height: var(--hit);
    }
  }

  @media (hover: hover) {
    button:not(.on):hover {
      color: var(--text);
    }
  }
</style>
