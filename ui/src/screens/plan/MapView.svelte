<script lang="ts">
  // The map of topics: cards with one square per task, joined by prerequisite curves, on one
  // layer that pans and zooms. Every fact here is also in text on the route.
  import { untrack } from 'svelte'
  import { MediaQuery } from 'svelte/reactivity'
  import { t } from '../../lib/i18n'
  import { IconButton, tooltip } from '../../lib/ui'
  import { panZoom } from './gestures'
  import { layout, neighbour, readingOrder, type Direction, type Placed } from './layout'
  import { packIdOf } from '../../lib/data/app.svelte'
  import { isLesson } from '../../lib/lessons/registry'
  import Mark from './Mark.svelte'
  import MapsNotice from './MapsNotice.svelte'
  import OtherMaps from './OtherMaps.svelte'
  import { nextStep } from './overview.svelte'
  import { planStore } from './plan.svelte'
  import { topicSheet } from './sheet.svelte'
  import { statusText, taskName, topicCards, topicTitle, type TopicCard } from './view'
  import { ZOOM_STEP, fit, keepVisible, pan, reveal, zoomAt, type View } from './viewport'

  const uid = $props.id()
  const narrow = new MediaQuery('max-width: 649px')

  // A goal of lessons shows its own steps only; the other topics stay folded below (D-125).
  const cards = $derived(topicCards().filter((c) => c.inPlan || !planStore.order.some(isLesson)))
  const next = $derived(nextStep())
  const heights: Record<string, number> = $state({})
  const width = $derived(narrow.current ? 172 : 264)
  const plan = $derived(
    layout(cards, heights, narrow.current ? { width, gapX: 16, gapY: 36, vertical: true, wrap: 2 } : { width, gapX: 88, gapY: 36, vertical: false, wrap: 1 }),
  )
  const placed = $derived(new Map(plan.nodes.map((n) => [n.id, n])))
  const byId = $derived(new Map(cards.map((c) => [c.id as string, c])))
  const ordered = $derived(readingOrder(plan.nodes).map((id) => byId.get(id)!))

  let w = $state(0)
  let h = $state(0)
  let view: View = $state.raw({ x: 0, y: 0, k: 1 })
  /** Buttons and keys glide; dragging and the wheel follow the hand. */
  let glide = $state(false)
  /** The learner has moved the map: a resize keeps their place. */
  let moved = false
  let wasNarrow = narrow.current
  const buttons: Record<string, HTMLButtonElement> = {}

  const size = () => ({ w, h })

  function set(v: View, smooth: boolean) {
    glide = smooth
    view = keepVisible(v, plan.bounds, size())
  }

  function move(v: View, smooth: boolean) {
    moved = true
    set(v, smooth)
  }

  /** The first view: the whole map if it stays readable, else its start with the current topic in
   * sight; clear of the zoom controls at the bottom. */
  function home(): View {
    const room = { w, h: h - 56 }
    const all = fit(plan.bounds, room, 24, 0.85)
    const at = placed.get(planStore.current?.topic ?? '')
    return at ? reveal(all, at, room) : all
  }

  $effect(() => {
    void plan
    const now = narrow.current
    if (!w || !h || !cards.every((c) => heights[c.id])) return
    untrack(() => {
      // Another arrangement of the topics: the old place means nothing there.
      if (now !== wasNarrow) moved = false
      wasNarrow = now
      set(moved ? view : home(), false)
    })
  })

  const zoom = (factor: number) => move(zoomAt(view, factor, w / 2, h / 2), true)
  const fitAll = () => move(fit(plan.bounds, size(), 24), true)

  const gestures = panZoom({
    pan: (dx, dy) => move(pan(view, dx, dy), false),
    zoom: (factor, x, y) => move(zoomAt(view, factor, x, y), false),
  })

  function show(box: Placed) {
    set(reveal(view, box, size()), true)
  }

  function focusNode(id: string) {
    buttons[id]?.focus({ preventScroll: true })
  }

  const ARROWS: Record<string, Direction> = { ArrowLeft: 'left', ArrowRight: 'right', ArrowUp: 'up', ArrowDown: 'down' }

  function onkeydown(e: KeyboardEvent) {
    // Browser and system shortcuts (Ctrl plus, Alt Left) are not ours.
    if (e.altKey || e.ctrlKey || e.metaKey) return
    if (e.key === '+' || e.key === '=') zoom(ZOOM_STEP)
    else if (e.key === '-') zoom(1 / ZOOM_STEP)
    else if (e.key === '0') fitAll()
    else {
      const id = (e.target as HTMLElement).dataset.id
      if (!id) return
      const to = ARROWS[e.key]
        ? neighbour(plan.nodes, id, ARROWS[e.key])
        : e.key === 'Home'
          ? ordered[0]?.id
          : e.key === 'End'
            ? ordered.at(-1)?.id
            : undefined
      if (to === undefined) return
      if (to) focusNode(to)
    }
    e.preventDefault()
  }

  function onfocus(e: FocusEvent, id: string) {
    const box = placed.get(id)
    if (box && (e.currentTarget as HTMLElement).matches(':focus-visible')) show(box)
  }

  const notes = (c: TopicCard) =>
    [
      ...c.tasks.map((n) => taskName(n)),
      next?.topic === c.id ? t('plan.map.nextIs', { task: next.title }) : '',
      ...c.requires.map((r) => t('plan.topic.buildsOn', { topic: topicTitle(r) })),
    ]
      .filter(Boolean)
      .join('. ')

  const stateLine = (c: TopicCard) =>
    c.inPlan ? statusText(c.status) : c.status.kind === 'new' || c.status.kind === 'after' ? t('plan.topic.outside') : `${t('plan.topic.outside')} · ${statusText(c.status)}`
  const met = (from: string) => byId.get(from)?.status.kind === 'done'
</script>

<div class="map" data-testid="knowledge-map">
  <div class="frame">
    <!-- Keys are handled for the nodes inside: the frame itself is not a control. -->
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <div
      class="canvas"
      role="group"
      aria-label={t('plan.map.label')}
      aria-describedby="{uid}-hint"
      data-testid="map-canvas"
      bind:clientWidth={w}
      bind:clientHeight={h}
      {onkeydown}
      {@attach gestures}
    >
      <p class="sr-only" id="{uid}-hint">{t('plan.map.hint')}</p>
      <div class="layer" class:glide data-testid="map-layer" style:transform="translate({view.x}px, {view.y}px) scale({view.k})">
        <svg class="edges" width="1" height="1" aria-hidden="true">
          {#each plan.edges as e (`${e.from}>${e.to}`)}
            <path d={e.d} class:met={met(e.from)} data-testid="map-edge" data-from={e.from} data-to={e.to} />
          {/each}
        </svg>
        {#each ordered as c (c.id)}
          {@const box = placed.get(c.id)!}
          <button
            type="button"
            class="node"
            class:outside={!c.inPlan}
            class:current={next?.topic === c.id}
            style:left="{box.x}px"
            style:top="{box.y}px"
            style:width="{box.w}px"
            aria-label="{c.title}, {stateLine(c)}"
            aria-describedby="{uid}-d-{c.id}"
            aria-haspopup="dialog"
            data-testid="map-node"
            data-id={c.id}
            data-state={c.status.kind}
            bind:this={buttons[c.id]}
            bind:offsetHeight={heights[c.id]}
            onfocus={(e) => onfocus(e, c.id)}
            onclick={() => topicSheet.open(packIdOf(c.id))}
          >
            <span class="title">{c.title}</span>
            <span class="state">{stateLine(c)}</span>
            {#if c.tasks.length}
              <span class="squares">
                {#each c.tasks as n (n.id)}
                  <Mark category={n.category} weak={n.weak} task={n.id} label={taskName(n)} next={next?.topic === c.id && next.task === n.id} />
                {/each}
              </span>
            {/if}
          </button>
          <span class="sr-only" id="{uid}-d-{c.id}">{notes(c)}</span>
        {/each}
      </div>
    </div>

    <div class="notices"><MapsNotice onread={() => ordered[0] && focusNode(ordered[0].id)} /></div>

    <div class="zoom" role="group" aria-label={t('plan.map.zoom')}>
      <button type="button" aria-label={t('plan.map.zoomOut')} {@attach tooltip(t('plan.map.zoomOut'))} onclick={() => zoom(1 / ZOOM_STEP)}>−</button>
      <IconButton icon="focus" label={t('plan.map.fit')} onclick={fitAll} />
      <button type="button" aria-label={t('plan.map.zoomIn')} {@attach tooltip(t('plan.map.zoomIn'))} onclick={() => zoom(ZOOM_STEP)}>+</button>
    </div>
  </div>
  <div class="below"><OtherMaps /></div>
</div>

<style>
  .map {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-height: 0;
  }

  .frame {
    position: relative;
    display: flex;
    flex: 1;
    min-height: 220px;
    border: var(--border) solid var(--line-strong);
    border-radius: var(--radius-2xl);
    background-color: var(--surface-sunken);
    background-image: radial-gradient(var(--line-strong) 1px, transparent 1px);
    background-size: 22px 22px;
  }

  .canvas {
    position: relative;
    flex: 1;
    min-width: 0;
    /* clip, not hidden: focusing a node must never scroll the box under the transform. */
    overflow: clip;
    border-radius: inherit;
    cursor: grab;
    touch-action: none;
    user-select: none;
  }

  .canvas:active {
    cursor: grabbing;
  }

  .layer {
    position: absolute;
    top: 0;
    left: 0;
    transform-origin: 0 0;
  }

  .glide {
    transition: transform var(--dur-panel) var(--ease-spring);
  }

  .edges {
    position: absolute;
    top: 0;
    left: 0;
    overflow: visible;
    pointer-events: none;
  }

  path {
    fill: none;
    stroke: var(--control-border);
    stroke-width: 1.75;
    stroke-dasharray: 4 5;
  }

  path.met {
    stroke: var(--success);
    stroke-dasharray: none;
  }

  .node {
    position: absolute;
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: var(--space-3) var(--space-4) var(--space-4);
    border: var(--border) solid var(--line-strong);
    border-radius: var(--radius-xl);
    background: var(--surface);
    color: var(--text);
    box-shadow: var(--shadow-1);
    text-align: left;
    cursor: pointer;
    transition:
      border-color var(--dur-fast) var(--ease-out),
      background-color var(--dur-fast) var(--ease-out);
  }

  .node.current {
    border-color: var(--accent);
    box-shadow: 0 0 0 3px var(--accent-soft);
  }

  .node.outside {
    border-style: dashed;
    background: var(--surface-sunken);
    box-shadow: none;
  }

  @media (hover: hover) {
    .node:hover {
      border-color: var(--control-border-strong);
    }
  }

  .title {
    color: var(--text-strong);
    font-size: var(--text-body);
    font-weight: var(--weight-semibold);
    line-height: var(--leading-tight);
    overflow-wrap: anywhere;
  }

  @media (max-width: 649px) {
    .node .squares {
      gap: 5px;
    }
  }

  .outside .title {
    color: var(--text-muted);
    font-weight: var(--weight-medium);
  }

  .state {
    color: var(--text-muted);
    font-size: var(--text-meta);
    overflow-wrap: anywhere;
  }

  .squares {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-top: var(--space-2);
  }

  .notices {
    position: absolute;
    top: var(--space-3);
    left: var(--space-3);
    right: var(--space-3);
    display: flex;
    justify-content: flex-start;
    pointer-events: none;
  }

  .notices > :global(*) {
    pointer-events: auto;
  }

  .zoom {
    position: absolute;
    left: var(--space-3);
    bottom: var(--space-3);
    display: flex;
    gap: 2px;
    padding: 2px;
    border: var(--border) solid var(--line-strong);
    border-radius: var(--radius-md);
    background: var(--surface);
    box-shadow: var(--shadow-1);
  }

  .zoom button {
    min-width: var(--hit);
    min-height: var(--hit);
    border: 0;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--text-muted);
    font-size: var(--text-lead);
    cursor: pointer;
  }

  @media (hover: hover) {
    .zoom button:hover {
      background: var(--hover);
      color: var(--text);
    }
  }

  .below:not(:empty) {
    padding-top: var(--space-2);
  }

  /* The unfolded list scrolls in itself: the map keeps its height. */
  .below :global(.others ul) {
    max-height: 168px;
    overflow-y: auto;
  }

  @media (max-width: 649px) {
    .frame {
      border-width: var(--border) 0 0;
      border-radius: 0;
    }

    .node {
      padding: var(--space-3);
    }

    .title {
      font-size: var(--text-small);
    }

    .zoom {
      left: auto;
      right: var(--space-3);
    }

    .below:not(:empty) {
      padding: var(--space-2) var(--page-gutter);
    }
  }
</style>
