<script lang="ts">
  import { untrack } from 'svelte'
  import type { Goal, GoalStep } from '../../lib/bridge/places'
  import { t } from '../../lib/i18n'
  import { Icon, IconButton } from '../../lib/ui'
  import { PLACE_ICON } from '../../shell/place-icons'
  import { panZoom } from './gestures'
  import { links, picture } from './goals'
  import { alongEdge, goalLayout, readingOrder, type Direction } from './layout'
  import { ZOOM_STEP, fit, keepVisible, pan, reveal, zoomAt, type View } from './viewport'

  let { goal, mobile, select, selected }: { goal: Goal; mobile: boolean; select: (id: string) => void; selected: string } = $props()
  const icons = {
    slope: 'ruler', sine: 'activity', harmonic: 'orbit', parabola: 'chart-spline',
    ohm: 'circuit-board', 'powers-of-two': 'boxes', 'binary-search': 'search',
  } as const
  const uid = $props.id()
  const graph = $derived(goalLayout(goal.steps))
  const placed = $derived(new Map(graph.nodes.map(n => [n.id, n])))
  const order = $derived(mobile ? goal.steps : readingOrder(graph.nodes).map(id => goal.steps.find(s => s.id === id)!))
  const next = $derived(goal.steps.find(s => s.state === 'next'))
  let width = $state(0)
  let height = $state(0)
  let view = $state.raw<View>({ x: 0, y: 0, k: 1 })
  let active = $state('')
  const room = $derived({ w: width, h: height - 66 })
  const buttons: HTMLButtonElement[] = []
  const directions: Record<string, Direction> = { ArrowLeft: 'left', ArrowRight: 'right', ArrowUp: 'up', ArrowDown: 'down' }
  const gestures = panZoom({
    pan: (x, y) => move(pan(view, x, y)),
    zoom: (k, x, y) => move(zoomAt(view, k, x, y)),
  }, true)
  const lit = $derived.by(() => {
    const ids = new Set([active])
    for (const s of [...goal.steps].reverse()) if (ids.has(s.id)) s.requires.forEach(id => ids.add(id))
    for (const s of goal.steps) if (s.requires.includes(active)) ids.add(s.id)
    return ids
  })

  function move(v: View) { view = keepVisible(v, graph.bounds, room) }
  function zoom(k: number) { move(zoomAt(view, k, width / 2, room.h / 2)) }
  function fitAll() { move(fit(graph.bounds, room)) }
  function show(id: string, detail = false) {
    const box = placed.get(id)
    if (!mobile && box) move(reveal(view, box, { ...room, w: detail && width > 800 ? width - 440 : width }))
  }

  $effect(() => {
    if (mobile || !width || !height) return
    const home = fit(graph.bounds, room, 24, 0.84)
    untrack(() => { move(home); if (next) show(next.id) })
  })
  $effect(() => {
    const id = selected
    if (id) untrack(() => show(id, true))
  })

  function keys(e: KeyboardEvent, s: GoalStep, i: number) {
    if (e.altKey || e.ctrlKey || e.metaKey) return
    const dir = directions[e.key]
    if (e.key === 'Home') buttons[0]?.focus()
    else if (e.key === 'End') buttons[order.length - 1]?.focus()
    else if (dir) {
      const id = alongEdge(graph.nodes, graph.edges, s.id, dir)
      const index = mobile ? i + (dir === 'up' || dir === 'left' ? -1 : 1) : order.findIndex(v => v.id === id)
      buttons[index]?.focus({ preventScroll: !mobile })
    } else if (mobile) return
    else if (e.key === '+' || e.key === '=') zoom(ZOOM_STEP)
    else if (e.key === '-') zoom(1 / ZOOM_STEP)
    else if (e.key === '0') fitAll()
    else return
    e.preventDefault()
  }
</script>

<div class="map" class:mobile data-testid="knowledge-map">
  <div class="canvas" role="group" aria-label={t('plan.map.label')} aria-describedby={mobile ? undefined : uid}
    data-testid="map-canvas" bind:clientWidth={width} bind:clientHeight={height} {@attach mobile ? undefined : gestures}
    style:background-position="{view.x}px {view.y}px" style:background-size="{22 * view.k}px {22 * view.k}px">
    <p class="sr-only" id={uid}>{t('plan.map.hint')}</p>
    <div class="layer" data-testid="map-layer" style:transform={mobile ? undefined : `translate(${view.x}px,${view.y}px) scale(${view.k})`}>
      {#if !mobile}
        <svg width="1" height="1" aria-hidden="true">
          {#each graph.edges as edge}
            <path d={edge.d} class:highlight={active ? lit.has(edge.from) && lit.has(edge.to) : edge.to === next?.id}
              data-testid="map-edge" data-from={edge.from} data-to={edge.to} />
          {/each}
        </svg>
      {/if}
      {#each order as s, i (s.id)}
        {@const box = placed.get(s.id)!}
        {@const model = picture(s, !goal.id)}
        <button type="button" class="node" data-testid="map-node" data-id={s.id} data-state={s.state} aria-haspopup="dialog"
          style:left={mobile ? undefined : box.x + 'px'} style:top={mobile ? undefined : box.y + 'px'}
          class:dim={!!active && !lit.has(s.id)} bind:this={buttons[i]}
          onpointerenter={e => { if (e.pointerType === 'mouse') active = s.id }} onpointerleave={() => active = ''}
          onfocus={e => { if (e.currentTarget.matches(':focus-visible')) { show(s.id); active = s.id } }}
          onblur={() => active = ''} onkeydown={e => keys(e, s, i)} onclick={() => select(s.id)}>
          <span class="tile"><Icon name={model ? icons[model] : PLACE_ICON[goal.subject]} /></span>
          <span class="text">
            <strong>{s.title}</strong>
            <small>
              {#if s.state === 'settled'}<Icon name="check" />{:else if s.state === 'review'}<Icon name="history" />{:else}<i></i>{/if}
              {t(`plan.goal.${s.state}`)}
            </small>
            {#each links(goal, s).before as prev}
              <span class:sr-only={!mobile} class="build">{t('plan.topic.buildsOn', { topic: prev.title })}</span>
            {/each}
          </span>
        </button>
      {/each}
    </div>
  </div>
  {#if !mobile}
    <div class="tools">
      <div role="group" aria-label={t('plan.map.zoom')}>
        <button aria-label={t('plan.map.zoomOut')} onclick={() => zoom(1 / ZOOM_STEP)}>−</button>
        <button onclick={() => zoom(1 / view.k)}>{Math.round(view.k * 100)}%</button>
        <button aria-label={t('plan.map.zoomIn')} onclick={() => zoom(ZOOM_STEP)}>+</button>
        <IconButton icon="focus" label={t('plan.map.fit')} onclick={fitAll} />
      </div>
      <p>{t('plan.goal.drag')}</p>
    </div>
  {/if}
</div>

<style>
  .map { position: relative; flex: 1; min-height: 0; }
  .canvas {
    position: absolute; inset: 0; overflow: clip; touch-action: none; user-select: none; cursor: grab;
    background-image: radial-gradient(var(--line) 1px, transparent 1px);
  }
  .canvas:active { cursor: grabbing; }
  .layer { transform-origin: 0 0; }
  svg { position: absolute; overflow: visible; fill: none; stroke: var(--text-muted); stroke-width: 1.4; }
  .highlight { stroke: var(--subject); stroke-width: 2; }
  button { border: 0; background: transparent; color: var(--text-strong); cursor: pointer; font: inherit; }
  .node {
    position: absolute; width: 312px; height: 96px; display: flex; align-items: center; gap: 15px; padding: 0 17px;
    text-align: start; border-radius: 14px; background: var(--surface); box-shadow: var(--shadow-1), inset 0 0 0 1px var(--line);
    transition: opacity var(--dur-fast) var(--ease-out), background-color var(--dur-fast) var(--ease-out);
  }
  .tile { display: grid; place-items: center; width: 44px; height: 44px; flex: none; background: var(--surface-raised); border-radius: 9px; }
  .tile :global(.icon) { width: 24px; height: 24px; }
  .text { min-width: 0; overflow-wrap: anywhere; }
  strong { display: -webkit-box; line-clamp: 2; -webkit-line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; font-size: 16px; font-weight: 500; line-height: 21px; }
  small, .build { display: flex; align-items: center; gap: 6px; margin-top: 6px; font-size: 14px; color: var(--text-muted); }
  i { width: 10px; height: 10px; border-radius: 50%; border: 1px solid currentColor; }
  [data-state=next] { background: var(--subject-layer); }
  /* The muted colour falls under AA on the tinted card. */
  [data-state=next] .build { color: var(--text); }
  [data-state=next] .tile { background: var(--subject-soft); color: var(--subject); }
  [data-state=next] i { background: currentColor; }
  [data-state=learning] i { background: linear-gradient(to right, currentColor 50%, transparent 50%); }
  [data-state=next] small, [data-state=learning] small { color: var(--subject); }
  [data-state=settled] small { color: var(--success); }
  [data-state=review] small { color: var(--warning); }
  .tools, .tools div { display: flex; align-items: center; }
  .tools { position: absolute; left: 20px; bottom: 18px; gap: 16px; font-size: 13px; color: var(--text-muted); }
  .tools div { background: var(--surface); padding: 2px 6px; border-radius: 10px; box-shadow: var(--shadow-1); }
  .tools button { min-width: max(36px, var(--hit)); min-height: max(36px, var(--hit)); border-radius: 8px; }
  @media (hover: hover) {
    button:hover { background-color: var(--surface-raised); }
    .dim { opacity: .55; }
  }
  .mobile .canvas { position: static; touch-action: auto; overflow: visible; cursor: auto; background: none; }
  .mobile .node { position: relative; width: 100%; height: auto; min-height: 88px; padding-block: 14px; margin-bottom: 24px; }
  .mobile strong { display: block; }
  .mobile .node:not(:last-child)::after { content: ''; position: absolute; top: 100%; left: 39px; height: 24px; border-left: 1px solid var(--line-strong); }
  .mobile .dim { opacity: 1; }
</style>
