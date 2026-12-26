<script lang="ts">
  // The graph of a function the core sampled: FunctionPlotCard draws only block.points,
  // shows a readout for the nearest point under pointer or keyboard, and can unfold the
  // core's table of values.
  import { t } from '../../../lib/i18n'
  import Button from '../../../lib/ui/Button.svelte'
  import DataTable from '../../../lib/ui/DataTable.svelte'
  import { measureWidth } from '../../../lib/ui/measure-width'
  import { asLink } from '../../../lib/ui/meaning'
  import { meaningColours } from '../../../lib/ui/meaning-colours.svelte'
  import { num } from '../format'
  import { nearest, niceTicks, path, segments } from './plot'
  import type { RedrawControls } from './redraw.svelte'
  import RedrawMenu from './RedrawMenu.svelte'
  import type { PlotBlock } from './scene'

  interface Props {
    block: PlotBlock
    redraw?: RedrawControls
  }

  type Row = Record<string, string>

  let { block, redraw }: Props = $props()
  const uid = $props.id()
  const link = $derived(meaningColours.on ? asLink(block.link) : undefined)

  let width = $state(0)
  let open = $state(false)
  /** Index of the last picked point; kept after the pointer leaves so the readout stays. */
  let index: number | null = $state(null)
  let hovering = $state(false)
  let focused = $state(false)
  let svgEl: SVGSVGElement | null = $state(null)

  const xMin = $derived(Number.isFinite(block.x[0]) && Number.isFinite(block.x[1]) ? Math.min(block.x[0], block.x[1]) : 0)
  const xMax = $derived(Number.isFinite(block.x[0]) && Number.isFinite(block.x[1]) ? Math.max(block.x[0], block.x[1]) : 1)
  const yMin = $derived(Number.isFinite(block.y[0]) && Number.isFinite(block.y[1]) ? Math.min(block.y[0], block.y[1]) : 0)
  const yMax = $derived(Number.isFinite(block.y[0]) && Number.isFinite(block.y[1]) ? Math.max(block.y[0], block.y[1]) : 1)

  const hasValues = $derived(block.points.some((p) => p[1] !== null && Number.isFinite(p[1])))

  // num() rounds to 3 decimals; a small domain needs more digits to tell points apart.
  function decimalsForSpan(span: number): number {
    if (!Number.isFinite(span) || span <= 0) return 8
    if (span >= 1) return 3
    return Math.min(8, 3 + Math.ceil(-Math.log10(span)))
  }

  function labelDecimals(ticks: number[], span: number): number {
    let step = 0
    if (ticks.length > 1) step = Math.abs(ticks[1] - ticks[0])
    if (step > 0 && Number.isFinite(step)) {
      return Math.max(0, Math.min(12, -Math.floor(Math.log10(step) + 1e-9)))
    }
    return decimalsForSpan(span)
  }

  const xDec = $derived(decimalsForSpan(xMax - xMin))
  const yDec = $derived(decimalsForSpan(yMax - yMin))

  // The SVG viewBox is in CSS pixels (width follows the card, height is about 0.56 of it),
  // so tick labels keep their real 11 px size at every width.
  const geom = $derived.by(() => {
    const W = Math.max(1, Math.round(width > 0 ? width : 320))
    const H = Math.round(Math.min(320, Math.max(200, W * 0.56)))
    const top = 12
    const bottom = 26
    const right = 14

    const yRaw = niceTicks(yMin, yMax, Math.max(2, Math.min(6, Math.floor((H - top - bottom) / 30))))
    const yLabelDec = labelDecimals(yRaw, yMax - yMin)
    const yLabels = yRaw.map((v) => ({ v, label: num(v, yLabelDec) }))
    const widestY = yLabels.reduce((m, l) => Math.max(m, l.label.length), 0)
    // Reserve room for the widest y label plus the 8 px gap so labels never leave the card.
    const left = Math.max(32, Math.ceil(widestY * 6.8) + 12)
    const plotW = Math.max(24, W - left - right)
    const plotH = Math.max(24, H - top - bottom)

    const xProbe = niceTicks(xMin, xMax, Math.max(2, Math.min(8, Math.floor(plotW / 56))))
    const xProbeDec = labelDecimals(xProbe, xMax - xMin)
    const widestX = xProbe.reduce((m, v) => Math.max(m, num(v, xProbeDec).length), 1)
    const xAbout = Math.max(2, Math.min(10, Math.floor(plotW / (widestX * 6.8 + 16))))
    const xRaw = niceTicks(xMin, xMax, xAbout)
    const xLabelDec = labelDecimals(xRaw, xMax - xMin)

    const xSpan = xMax - xMin
    const ySpan = yMax - yMin
    const sx = (x: number) => (xSpan > 0 ? left + ((x - xMin) / xSpan) * plotW : left + plotW / 2)
    const sy = (y: number) => (ySpan > 0 ? top + ((yMax - y) / ySpan) * plotH : top + plotH / 2)

    const xTicks = xRaw.map((v) => {
      const px = sx(v)
      const label = num(v, xLabelDec)
      const half = label.length * 3.3
      // Keep the first and last label inside the card instead of letting half of it overflow.
      const anchor: 'start' | 'middle' | 'end' = px - half < 4 ? 'start' : px + half > W - 4 ? 'end' : 'middle'
      return { v, px, label, anchor }
    })
    const yTicks = yLabels.map(({ v, label }) => ({ v, py: sy(v), label }))

    // Axes pass through 0 when it is in range; otherwise they sit on the plot border.
    const zeroX = xMin <= 0 && xMax >= 0 ? sx(0) : xMin > 0 ? left : left + plotW
    const zeroY = yMin <= 0 && yMax >= 0 ? sy(0) : yMin > 0 ? top + plotH : top

    const curves = segments(block.points, [yMin, yMax]).map((s) => path(s, sx, sy))

    return { W, H, left, top, right, bottom, plotW, plotH, xTicks, yTicks, zeroX, zeroY, sx, sy, curves }
  })

  const defaultIndex = $derived(block.points.length > 0 ? nearest(block.points, Math.min(xMax, Math.max(xMin, 0))) : -1)
  const current = $derived(index !== null && index >= 0 && index < block.points.length ? block.points[index] : null)

  function pointText(p: [number, number | null] | null): string {
    if (!p) return ''
    const xs = num(p[0], xDec)
    if (p[1] === null || !Number.isFinite(p[1])) return t('lesson.plot.noValue', { x: xs })
    return t('lesson.plot.value', { x: xs, y: num(p[1], yDec) })
  }

  const readText = $derived(pointText(current))
  const shown = $derived(hovering || focused)
  const cursor = $derived.by(() => {
    if (!current || !hasValues) return null
    const [x, y] = current
    const py = y !== null && Number.isFinite(y) && y >= yMin && y <= yMax ? geom.sy(y) : null
    return { px: geom.sx(x), py }
  })

  function pick(ev: PointerEvent) {
    if (!hasValues || block.points.length === 0 || !svgEl) return
    const rect = svgEl.getBoundingClientRect()
    if (rect.width <= 0) return
    const px = ((ev.clientX - rect.left) / rect.width) * geom.W
    const frac = Math.min(1, Math.max(0, (px - geom.left) / geom.plotW))
    const dataX = xMin + frac * (xMax - xMin)
    const i = nearest(block.points, dataX)
    if (i >= 0) {
      index = i
      hovering = true
    }
  }

  function focusCursor() {
    focused = true
    if (index === null) index = defaultIndex >= 0 ? defaultIndex : 0
  }

  function moveCursor(value: number) {
    if (!Number.isFinite(value)) return
    const i = Math.round(value)
    if (i >= 0 && i < block.points.length) index = i
  }

  const showExpr = $derived(block.expr.trim() !== '' && block.expr.trim() !== block.title.trim())

  const columns: { key: 'x' | 'y'; label: string; numeric?: boolean }[] = [
    { key: 'x', label: 'x', numeric: true },
    { key: 'y', label: 'y', numeric: true },
  ]
  const rows: Row[] = $derived(
    block.table.map(([x, y]) => ({
      x: num(x, xDec),
      y: y === null || !Number.isFinite(y) ? '–' : num(y, yDec),
    })),
  )
</script>

<figure class="plot-card" data-testid="plot-card" data-link={link}>
  <figcaption class="cap">
    <div class="cap-text">
      <span class="title">{block.title}</span>
      {#if showExpr}<span class="expr">{block.expr}</span>{/if}
    </div>
    {#if redraw}<RedrawMenu controls={redraw} />{/if}
  </figcaption>

  <p class="readout" data-testid="plot-readout">{readText}</p>

  <div class="frame" use:measureWidth={(w) => (width = w)}>
    <svg
      bind:this={svgEl}
      class="plot"
      viewBox="0 0 {geom.W} {geom.H}"
      width={geom.W}
      height={geom.H}
      role="img"
      aria-label={t('lesson.plot.label', { expr: block.expr })}
      onpointerdown={pick}
      onpointermove={pick}
      onpointerleave={() => (hovering = false)}
      onpointercancel={() => (hovering = false)}
      onpointerup={(ev) => {
        if (ev.pointerType === 'touch') hovering = false
      }}
    >
      <defs>
        <clipPath id="{uid}-clip">
          <rect x={geom.left} y={geom.top} width={geom.plotW} height={geom.plotH} />
        </clipPath>
      </defs>
      <g class="grid" aria-hidden="true">
        {#each geom.xTicks as tk (tk.v)}
          <line x1={tk.px} y1={geom.top} x2={tk.px} y2={geom.top + geom.plotH} />
        {/each}
        {#each geom.yTicks as tk (tk.v)}
          <line x1={geom.left} y1={tk.py} x2={geom.left + geom.plotW} y2={tk.py} />
        {/each}
      </g>
      <g class="axes" aria-hidden="true">
        <line x1={geom.zeroX} y1={geom.top} x2={geom.zeroX} y2={geom.top + geom.plotH} />
        <line x1={geom.left} y1={geom.zeroY} x2={geom.left + geom.plotW} y2={geom.zeroY} />
      </g>
      <g class="ticks" aria-hidden="true">
        {#each geom.yTicks as tk (tk.v)}
          <text x={geom.left - 8} y={tk.py + 4} text-anchor="end">{tk.label}</text>
        {/each}
        {#each geom.xTicks as tk (tk.v)}
          <text x={tk.px} y={geom.H - 7} text-anchor={tk.anchor}>{tk.label}</text>
        {/each}
      </g>
      <g clip-path="url(#{uid}-clip)" aria-hidden="true">
        {#each geom.curves as d, i (i)}
          <path class="curve" {d} />
        {/each}
        {#if shown && cursor}
          <line class="guide" x1={cursor.px} y1={geom.top} x2={cursor.px} y2={geom.top + geom.plotH} />
          {#if cursor.py !== null}
            <circle class="halo" cx={cursor.px} cy={cursor.py} r="6" />
            <circle class="dot" cx={cursor.px} cy={cursor.py} r="3.5" />
          {/if}
        {/if}
      </g>
    </svg>

    {#if hasValues && block.points.length > 0}
      <input
        class="cursor sr-only"
        type="range"
        min="0"
        max={Math.max(0, block.points.length - 1)}
        step="1"
        value={index ?? (defaultIndex >= 0 ? defaultIndex : 0)}
        aria-label={t('lesson.plot.cursor')}
        aria-valuetext={readText || undefined}
        onfocus={focusCursor}
        onblur={() => (focused = false)}
        oninput={(ev) => moveCursor(ev.currentTarget.valueAsNumber)}
        data-testid="plot-cursor"
      />
    {/if}
  </div>

  {#if !hasValues}
    <p class="empty" data-testid="plot-empty">{t('lesson.plot.empty')}</p>
  {/if}

  <div class="bar">
    <Button
      variant="quiet"
      size="sm"
      icon="table"
      aria-expanded={open}
      aria-controls="{uid}-table"
      onclick={() => (open = !open)}
      data-testid="plot-table-toggle"
    >
      {t('lesson.plot.table')}
    </Button>
  </div>

  {#if redraw?.state === 'failed'}
    <p class="redraw-failed" role="status" data-testid="redraw-failed">{t('lesson.redraw.failed')}</p>
  {/if}

  <div class="drawer" class:open id="{uid}-table" inert={!open} aria-hidden={!open}>
    <div class="drawer-inner">
      <div class="drawer-body">
        <DataTable caption={t('lesson.plot.table')} hideCaption {columns} {rows} />
      </div>
    </div>
  </div>
</figure>

<style>
  .plot-card {
    display: flex;
    flex-direction: column;
    margin: 0;
    overflow: hidden;
    border: var(--border) solid var(--line-strong);
    border-radius: var(--radius-lg);
    background: var(--surface);
  }

  @media (hover: hover) {
    .plot-card:hover :global(.redraw-trigger),
    .plot-card:focus-within :global(.redraw-trigger) {
      opacity: 1;
    }
  }

  /* The curve takes the colour of the words and symbols it is linked to. */
  .plot-card[data-link='1'] {
    --plot: var(--link-1);
  }

  .plot-card[data-link='2'] {
    --plot: var(--link-2);
  }

  .plot-card[data-link='3'] {
    --plot: var(--link-3);
  }

  .cap {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: var(--space-2);
    padding: var(--space-3) var(--space-4) 0;
    min-width: 0;
  }

  .cap-text {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
    flex: 1;
  }

  .title {
    color: var(--text);
    font-size: var(--text-nav);
    font-weight: var(--weight-medium);
    letter-spacing: var(--tracking-nav);
    overflow-wrap: anywhere;
  }

  .expr {
    color: var(--text-muted);
    font-family: var(--font-mono);
    font-size: var(--text-meta);
    overflow-wrap: anywhere;
  }

  .readout {
    height: 20px;
    margin: var(--space-1) var(--space-4) 0;
    overflow: hidden;
    color: var(--text-muted);
    font-family: var(--font-mono);
    font-size: var(--text-meta);
    font-variant-numeric: tabular-nums;
    line-height: 20px;
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  .frame {
    position: relative;
    margin: 0 var(--space-2);
    border-radius: var(--radius-sm);
    touch-action: pan-y;
    cursor: crosshair;
  }

  .frame:has(input:focus-visible) {
    outline: var(--focus-width) solid var(--focus-ring);
    outline-offset: var(--focus-offset);
  }

  .plot {
    display: block;
    width: 100%;
    height: auto;
  }

  .grid,
  .axes {
    shape-rendering: crispEdges;
  }

  .grid line {
    stroke: var(--line);
    stroke-width: 1;
  }

  .axes line {
    stroke: var(--line-strong);
    stroke-width: 1;
  }

  .ticks text {
    fill: var(--text-muted);
    font-family: var(--font-mono);
    font-size: var(--text-tiny);
    font-variant-numeric: tabular-nums;
  }

  .curve {
    fill: none;
    stroke: var(--plot);
    stroke-width: 2.25;
    stroke-linecap: round;
    stroke-linejoin: round;
  }

  .guide {
    stroke: var(--line-strong);
    stroke-width: 1;
  }

  .halo {
    fill: var(--surface);
  }

  .dot {
    fill: var(--plot);
  }

  .cursor:focus-visible {
    outline: none;
  }

  .empty {
    margin: 0;
    padding: var(--space-1) var(--space-4) var(--space-2);
    color: var(--text-muted);
    font-size: var(--text-nav);
  }

  .bar {
    display: flex;
    padding: var(--space-1) var(--space-2) var(--space-2);
  }

  .redraw-failed {
    margin: 0;
    padding: 0 var(--space-4) var(--space-2);
    color: var(--text-muted);
    font-size: var(--text-meta);
    line-height: 1.4;
  }

  .drawer {
    display: grid;
    grid-template-rows: 0fr;
    opacity: 0;
    transition:
      grid-template-rows var(--dur-panel) var(--ease-spring),
      opacity var(--fade-panel) var(--ease-spring);
  }

  .drawer.open {
    grid-template-rows: 1fr;
    opacity: 1;
  }

  .drawer-inner {
    min-height: 0;
    overflow: hidden;
  }

  .drawer-body {
    padding: 0 var(--space-3) var(--space-3);
  }
</style>
