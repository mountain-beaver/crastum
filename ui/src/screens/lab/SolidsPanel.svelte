<script lang="ts">
  // The solids: one card with the model (left, or on top on phones), the controls and a result
  // strip pinned to the bottom of the card (D-57). The canvas redraws only on input, a size
  // change or a theme change, never while idle (C2 rule applied to the lab, D3).
  import { onDestroy, onMount } from 'svelte'
  import { content } from '../../lib/bridge/content'
  import { locale, t } from '../../lib/i18n'
  import { theme } from '../../lib/theme/theme.svelte'
  import { Button, Chip, DataTable, Icon, Segmented, Sheet } from '../../lib/ui'
  import { fmt, sliceHeight, type Dims, type SolidKind } from './model'
  import { LabReadings, prediction } from './core.svelte'
  import { labMemory, startingMemory } from './memory'
  import { clampPitch, drawScene, readPalette, type Palette } from './scene'

  const lab = content.lab()
  const uid = $props.id()

  let solid: SolidKind = $state(labMemory.solid)
  let radius = $state(labMemory.radius)
  let height = $state(labMemory.height)
  let slice = $state(labMemory.slice)
  let yaw = $state(labMemory.yaw)
  let pitch = $state(labMemory.pitch)
  let answer = $state(labMemory.answer)
  let stale = $state(labMemory.stale)

  // Keep the settings for the session (other models, other areas).
  $effect(() => {
    Object.assign(labMemory, { solid, radius, height, slice, yaw, pitch, answer, stale })
  })

  const dims: Dims = $derived({ solid, radius, height, slice })
  const solidName = $derived(t(`lab.solid.${solid}`))

  // Every number shown comes from the core (`labReading`); the drawing alone uses the model.
  const readings = new LabReadings()
  $effect(() => {
    readings.request({ shape: solid, radius_cm: radius, height_cm: height, slice_percent: slice })
  })
  /** The reading belongs to the controls on screen (a late reply for older ones is not shown). */
  const m = $derived(readings.reading?.measurements ?? null)
  const vol = $derived(m ? m.volume_in_pi_cm3 * Math.PI : null)
  const area = $derived(m ? m.slice_area_in_pi_cm2 * Math.PI : null)
  const show = (n: number | null) => (n === null ? '–' : fmt(n))
  const summary = $derived(
    t('lab.stage.summary', {
      radius: fmt(radius),
      height: fmt(height),
      slice: fmt(slice),
      sliceRadius: show(m?.slice_radius_cm ?? null),
    }),
  )

  onMount(() => {
    void prediction.load()
  })

  const solids = $derived([
    { value: 'cylinder' as const, label: t('lab.solid.cylinder') },
    { value: 'cone' as const, label: t('lab.solid.cone') },
  ])

  // Slider rows. `fill` is the filled share of the track (CSSOM custom property, CSP-safe).
  const fields = $derived([
    { id: 'radius' as const, label: t('lab.radius'), range: lab.radius, value: radius, text: t('lab.value.cm', { value: fmt(radius) }) },
    { id: 'height' as const, label: t('lab.height'), range: lab.height, value: height, text: t('lab.value.cm', { value: fmt(height) }) },
    { id: 'slice' as const, label: t('lab.slice'), range: lab.slice, value: slice, text: t('lab.value.percent', { value: fmt(slice) }) },
  ])
  function retireAnswer() {
    if (answer !== null) stale = true
    answer = null
    prediction.retire()
  }
  const setters = {
    radius: (v: number) => {
      retireAnswer()
      radius = v
    },
    height: (v: number) => {
      retireAnswer()
      height = v
    },
    slice: (v: number) => (slice = v),
  }
  const fill = (f: { range: { min: number; max: number }; value: number }) =>
    `${(100 * (f.value - f.range.min)) / (f.range.max - f.range.min)}%`

  // ---------------------------------------------------------------- drawing
  let stage: HTMLDivElement | undefined = $state()
  let canvas: HTMLCanvasElement | undefined = $state()
  let size = $state({ w: 0, h: 0 })
  let frame = 0
  // Token colours are read once per theme, not on every frame.
  let palette: Palette | undefined
  let paletteScheme = ''

  function paint() {
    frame = 0
    if (!canvas || size.w === 0 || size.h === 0) return
    const ctx = canvas.getContext('2d')
    if (!ctx) return
    // Backing store at device resolution (capped at 2), resized only when the size changes (I19).
    const dpr = Math.min(2, window.devicePixelRatio || 1)
    const pw = Math.round(size.w * dpr)
    const ph = Math.round(size.h * dpr)
    if (canvas.width !== pw || canvas.height !== ph) {
      canvas.width = pw
      canvas.height = ph
    }
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0)
    if (!palette || paletteScheme !== theme.scheme) {
      palette = readPalette()
      paletteScheme = theme.scheme
    }
    drawScene(ctx, size.w, size.h, dims, { yaw, pitch }, palette)
  }

  // One frame at most per change; nothing is scheduled while the scene rests.
  function schedule() {
    if (!frame) frame = requestAnimationFrame(paint)
  }

  $effect(() => {
    void [dims, yaw, pitch, size, theme.scheme, locale.current]
    schedule()
  })

  $effect(() => {
    if (!stage) return
    const ro = new ResizeObserver(([entry]) => {
      const w = entry.contentRect.width
      const h = entry.contentRect.height
      if (w !== size.w || h !== size.h) size = { w, h }
    })
    ro.observe(stage)
    return () => ro.disconnect()
  })

  // Moving the window to a display with another scale changes no CSS size: watch the ratio itself.
  $effect(() => {
    let query: MediaQueryList | undefined
    const watch = () => {
      query = matchMedia(`(resolution: ${window.devicePixelRatio}dppx)`)
      query.addEventListener('change', onchange, { once: true })
    }
    const onchange = () => {
      schedule()
      watch()
    }
    watch()
    return () => query?.removeEventListener('change', onchange)
  })

  onDestroy(() => {
    if (frame) cancelAnimationFrame(frame)
    readings.stop()
  })

  // ---------------------------------------------------------------- rotation
  // `locked`: a finger turns the model only once its movement is clearly horizontal; until then the
  // browser may still turn the gesture into a page scroll, which must not nudge the model.
  let drag: { id: number; x: number; y: number; startX: number; startY: number; locked: boolean } | null = $state(null)

  function onpointerdown(e: PointerEvent) {
    if (e.pointerType === 'mouse' && e.button !== 0) return
    drag = { id: e.pointerId, x: e.clientX, y: e.clientY, startX: e.clientX, startY: e.clientY, locked: e.pointerType !== 'touch' }
    try {
      canvas?.setPointerCapture(e.pointerId)
    } catch {
      /* the pointer is gone already */
    }
  }

  function onpointermove(e: PointerEvent) {
    if (!drag || e.pointerId !== drag.id) return
    let { locked } = drag
    if (!locked) {
      const dx = Math.abs(e.clientX - drag.startX)
      const dy = Math.abs(e.clientY - drag.startY)
      if (dx < 6 && dy < 6) return
      if (dx <= dy) return
      locked = true
      yaw += (e.clientX - drag.startX) * 0.01
    } else {
      yaw += (e.clientX - drag.x) * 0.01
      // A finger moving vertically scrolls the page (touch-action: pan-y); only a mouse or pen tilts.
      if (e.pointerType !== 'touch') pitch = clampPitch(pitch + (e.clientY - drag.y) * 0.01)
    }
    drag = { ...drag, x: e.clientX, y: e.clientY, locked }
  }

  function onpointerend(e: PointerEvent) {
    if (drag && e.pointerId === drag.id) drag = null
  }

  function onkeydown(e: KeyboardEvent) {
    // Alt+Left (back), Ctrl/Cmd+Arrow and friends belong to the browser and the OS.
    if (e.altKey || e.ctrlKey || e.metaKey) return
    const step = e.shiftKey ? 3 : 1
    if (e.key === 'ArrowLeft') yaw -= 0.13 * step
    else if (e.key === 'ArrowRight') yaw += 0.13 * step
    else if (e.key === 'ArrowUp') pitch = clampPitch(pitch + 0.1 * step)
    else if (e.key === 'ArrowDown') pitch = clampPitch(pitch - 0.1 * step)
    else return
    e.preventDefault()
  }

  // ---------------------------------------------------------------- reset, announcements
  let resetTick = $state(0)
  let announce = $state('')
  let announcedReset = 0
  let started = false

  function reset() {
    const first = startingMemory()
    solid = first.solid
    radius = first.radius
    height = first.height
    slice = first.slice
    yaw = first.yaw
    pitch = first.pitch
    answer = null
    stale = false
    prediction.retire()
    resetTick++
  }

  // The live region stays mounted and announces the whole result once the learner pauses (E8).
  $effect(() => {
    if (!m) return
    const text = t('lab.result.announce', { solid: solidName, volume: show(vol), area: show(area), slice: fmt(slice), sliceRadius: fmt(m.slice_radius_cm) })
    const tick = resetTick
    if (!started) {
      started = true
      return
    }
    const id = setTimeout(() => {
      announce = (tick !== announcedReset ? `${t('lab.reset.done')} ` : '') + text
      announcedReset = tick
    }, 400)
    return () => clearTimeout(id)
  })

  // ---------------------------------------------------------------- data table
  let tableOpen = $state(false)
  // The core's table: slice height (% of the height) and slice area (multiples of π cm²) at
  // 0, 25, 50, 75 and 100 % and at the current slice. The UI labels its own columns.
  const table = $derived.by(() => {
    const rows = (readings.reading?.table.rows ?? []).map((r) => {
      const p = Number(r[0])
      const inPi = Number(r[1])
      return { slice: p, height: sliceHeight(dims, p), radius: Math.sqrt(Math.max(0, inPi)), area: inPi * Math.PI }
    })
    return { rows, current: rows.findIndex((r) => r.slice === slice) }
  })
  const tableColumns = $derived([
    { key: 'slice' as const, label: t('lab.table.slice'), numeric: true },
    { key: 'height' as const, label: t('lab.table.height'), numeric: true },
    { key: 'radius' as const, label: t('lab.table.radius'), numeric: true },
    { key: 'area' as const, label: t('lab.table.area'), numeric: true },
  ])
  const tableData = $derived(
    table.rows.map((r, i) => ({
      slice: i === table.current ? t('lab.table.current', { slice: fmt(r.slice) }) : fmt(r.slice),
      height: fmt(r.height),
      radius: fmt(r.radius),
      area: fmt(r.area),
    })),
  )

  // ---------------------------------------------------------------- prediction
  // An answer belongs to the radius and height it was given for: moving either slider retires it
  // for good (it does not come back when the slider returns), and the line says so. The verdict
  // and the repair are the core's receipt for the task `predict-cone`.
  const task = $derived(prediction.task)
  const options = $derived(task?.input.kind === 'choice' ? task.input.options : [])
  const receipt = $derived(answer !== null ? prediction.receipt : null)
  const feedback = $derived(
    answer === null
      ? stale
        ? t('lab.predict.stale')
        : ''
      : prediction.error
        ? prediction.error
        : !receipt || !prediction.volumes
          ? t('lab.predict.checking')
          : [
              t(receipt.correct ? 'lab.predict.correct' : 'lab.predict.wrong', {
                radius: fmt(radius),
                height: fmt(height),
                cylinder: fmt(prediction.volumes.cylinder),
                cone: fmt(prediction.volumes.cone),
              }),
              receipt.correct ? '' : (receipt.misconception?.repair ?? ''),
            ]
              .filter(Boolean)
              .join(' '),
  )

  function choose(key: string) {
    // One answer at a time: a click while the core is still grading the last one is not taken.
    if (prediction.busy) return
    answer = key
    stale = false
    void prediction.choose(key, { radius_cm: radius, height_cm: height })
  }
</script>

<div class="card" data-testid="solids-card">
  <div class="titlebar">
    <h2><Icon name="box" /><span>{t('lab.tab.solids')}</span></h2>
  </div>
  <div class="body">
    <div class="stage" bind:this={stage}>
      <!-- The model takes arrow keys itself, so assistive tech must pass them through: role application. -->
      <!-- svelte-ignore a11y_no_interactive_element_to_noninteractive_role -->
      <canvas
        bind:this={canvas}
        class:dragging={!!drag}
        tabindex="0"
        role="application"
        aria-roledescription={t('lab.stage.role')}
        aria-label={t('lab.stage.label', { solid: locale.current === 'de' ? solidName : solidName.toLowerCase() })}
        aria-describedby="{uid}-hint {uid}-summary"
        data-testid="solid-canvas"
        data-yaw={yaw.toFixed(3)}
        data-pitch={pitch.toFixed(3)}
        {onpointerdown}
        {onpointermove}
        onpointerup={onpointerend}
        onpointercancel={onpointerend}
        {onkeydown}
      ></canvas>
      <p class="hint" id="{uid}-hint">{t('lab.stage.hint')}</p>
      <p class="sr-only" id="{uid}-summary">{summary}</p>
    </div>

    <div class="controls">
      <div class="top">
        <Segmented bind:value={solid} label={t('lab.solid.label')} mode="pressed" options={solids} />
        <Button variant="ghost" size="sm" icon="rotate-ccw" onclick={reset}>{t('lab.reset')}</Button>
      </div>
      {#each fields as f (f.id)}
        <div class="field" data-testid="field-{f.id}">
          <label for="{uid}-{f.id}">{f.label}</label>
          <span class="val" aria-hidden="true">{f.text}</span>
          <input
            id="{uid}-{f.id}"
            type="range"
            min={f.range.min}
            max={f.range.max}
            step={f.range.step}
            value={f.value}
            aria-valuetext={f.text}
            style:--fill={fill(f)}
            oninput={(e) => setters[f.id](e.currentTarget.valueAsNumber)}
          />
        </div>
      {/each}
    </div>
  </div>

  <div class="strip" role="group" aria-label={t('lab.result.label')} aria-busy={readings.pending} data-testid="result-strip">
    {#if readings.error}
      <div class="metrics failed">
        <p class="error" role="alert" data-testid="result-error">{readings.error}</p>
        <Button size="sm" onclick={() => readings.retry()}>{t('action.retry')}</Button>
      </div>
    {:else}
      <dl class="metrics">
        <div class="metric">
          <dt>{t('lab.result.volume')}</dt>
          <dd data-testid="result-volume">{t('lab.result.cm3', { value: show(vol) })}</dd>
        </div>
        <div class="metric">
          <dt>{t('lab.result.area')}</dt>
          <dd data-testid="result-area">{t('lab.result.cm2', { value: show(area) })}</dd>
        </div>
      </dl>
    {/if}
    <Button size="sm" icon="table" aria-label={t('lab.table.open')} onclick={() => (tableOpen = true)}>{t('lab.table.button')}</Button>
  </div>
</div>

<p class="sr-only" role="status" data-testid="result-status">{announce}</p>

<Sheet bind:open={tableOpen} title={t('lab.table.title')}>
  <div class="table">
    <DataTable
      caption={t('lab.table.caption', { solid: solidName, radius: fmt(radius), height: fmt(height), volume: show(vol) })}
      columns={tableColumns}
      rows={tableData}
      rowHeader="slice"
      current={table.current >= 0 ? table.current : undefined}
    />
  </div>
</Sheet>

<section class="predict" aria-labelledby="{uid}-predict">
  <h2 id="{uid}-predict">{t('lab.predict.heading')}</h2>
  {#if prediction.loadError}
    <p class="error" role="alert" data-testid="prediction-error">{prediction.loadError}</p>
    <div class="retry"><Button size="sm" onclick={() => void prediction.load()}>{t('action.retry')}</Button></div>
  {:else}
    <p class="prompt" data-testid="prediction-prompt">{task?.prompt ?? t('lab.predict.loading')}</p>
  {/if}
  <div class="choices" role="group" aria-label={t('lab.predict.choices')} aria-busy={prediction.busy} data-testid="prediction-choices">
    {#each options as o (o.key)}
      <Chip state={answer === o.key && receipt ? (receipt.correct ? 'correct' : 'wrong') : 'idle'} data-key={o.key} onclick={() => choose(o.key)}>
        {o.text}
      </Chip>
    {/each}
  </div>
  <p class="feedback" role="status" data-testid="prediction-feedback">{feedback}</p>
</section>

<style>
  .card {
    border: var(--border) solid var(--line-strong);
    border-radius: var(--radius-lg);
    background: var(--surface);
  }

  .titlebar {
    display: flex;
    align-items: center;
    min-height: 48px;
    padding: var(--space-1) var(--space-4);
    border-bottom: var(--border) solid var(--line);
  }

  .titlebar h2 {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    min-width: 0;
    color: var(--text-strong);
    font-size: var(--text-body);
    overflow-wrap: anywhere;
  }

  .titlebar :global(.icon) {
    flex: none;
    width: var(--icon);
    height: var(--icon);
    color: var(--plot);
  }

  .body {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 300px;
  }

  .stage {
    position: relative;
    height: clamp(280px, 100vh - 480px, 460px);
    border-right: var(--border) solid var(--line);
    background: var(--bg-stage);
  }

  canvas {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    border-radius: inherit;
    touch-action: pan-y pinch-zoom;
    user-select: none;
    -webkit-tap-highlight-color: transparent;
  }

  canvas:focus-visible {
    outline-offset: -3px;
  }

  @media (hover: hover) {
    canvas {
      cursor: grab;
    }

    canvas.dragging {
      cursor: grabbing;
    }
  }

  .hint {
    position: absolute;
    left: var(--space-4);
    bottom: var(--space-3);
    right: var(--space-4);
    color: var(--text-muted);
    font-size: var(--text-meta);
    pointer-events: none;
  }

  .controls {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    padding: var(--space-4) var(--space-5);
  }

  .top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
    margin-bottom: var(--space-1);
  }

  .field {
    display: grid;
    grid-template-columns: 1fr auto;
    grid-template-areas:
      'label value'
      'slider slider';
    align-items: baseline;
  }

  .field label {
    grid-area: label;
    font-size: var(--text-nav);
    color: var(--text);
  }

  .val {
    grid-area: value;
    font-family: var(--font-mono);
    font-size: var(--text-nav);
    font-variant-numeric: tabular-nums;
    color: var(--accent-text);
  }

  input[type='range'] {
    grid-area: slider;
    width: 100%;
    height: var(--hit);
    margin: 0;
    padding: 0;
    background: transparent;
    appearance: none;
    cursor: pointer;
    -webkit-tap-highlight-color: transparent;
  }

  input[type='range']::-webkit-slider-runnable-track {
    height: 4px;
    border-radius: var(--radius-pill);
    background: linear-gradient(to right, var(--accent) var(--fill), var(--control-border) var(--fill));
  }

  input[type='range']::-moz-range-track {
    height: 4px;
    border-radius: var(--radius-pill);
    background: var(--control-border);
  }

  input[type='range']::-moz-range-progress {
    height: 4px;
    border-radius: var(--radius-pill);
    background: var(--accent);
  }

  input[type='range']::-webkit-slider-thumb {
    width: 18px;
    height: 18px;
    margin-top: -7px;
    border: 2px solid var(--surface);
    border-radius: 50%;
    background: var(--accent);
    box-shadow: 0 0 0 1px var(--accent);
    appearance: none;
  }

  input[type='range']::-moz-range-thumb {
    width: 14px;
    height: 14px;
    border: 2px solid var(--surface);
    border-radius: 50%;
    background: var(--accent);
    box-shadow: 0 0 0 1px var(--accent);
  }

  /* The result strip closes the card (D-57). On a short screen it stays in view while the
     controls above it scroll, and rests at the card's bottom edge otherwise. */
  .strip {
    position: sticky;
    bottom: 0;
    z-index: 1;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-4);
    padding: var(--space-2) var(--space-4);
    border-top: var(--border) solid var(--line-strong);
    border-radius: 0 0 var(--radius-lg) var(--radius-lg);
    background: var(--surface);
  }

  .metrics {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-1) var(--space-6);
    min-width: 0;
  }

  .metric {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  dt {
    color: var(--text-muted);
    font-size: var(--text-meta);
  }

  dd {
    min-width: 11ch;
    margin: 0;
    color: var(--text-strong);
    font-family: var(--font-mono);
    font-size: var(--text-lead);
    font-weight: var(--weight-semibold);
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }

  /* Four numeric columns must fit a 393 px sheet without sideways scrolling. */
  .table :global(th),
  .table :global(td) {
    padding-inline: var(--space-2);
  }

  .predict {
    margin-top: var(--space-8);
  }

  h2 {
    font-size: var(--text-h2);
    font-weight: var(--weight-semibold);
  }

  .error {
    margin-top: var(--space-2);
    color: var(--danger);
    font-size: var(--text-small);
  }

  .failed {
    align-items: center;
    flex-wrap: wrap;
    gap: var(--space-3);
  }

  .failed .error {
    margin-top: 0;
  }

  .retry {
    margin-top: var(--space-2);
  }

  .prompt {
    margin-top: var(--space-2);
    color: var(--text);
    font-size: var(--text-body);
  }

  .choices {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
    margin-top: var(--space-3);
  }

  .feedback {
    min-height: 1.5em;
    margin-top: var(--space-3);
    color: var(--text);
    font-size: var(--text-small);
  }

  /* Phones and small tablets in portrait: model on top, controls below (M3, D-57). */
  @media (max-width: 799px) and (min-height: 481px) {
    .body {
      grid-template-columns: minmax(0, 1fr);
    }

    /* Each slider on one row (label, track, value): the height saved goes to the model. */
    .stage {
      height: clamp(220px, 36vh, 340px);
      border-right: 0;
      border-bottom: var(--border) solid var(--line);
    }
  }

  @media (max-width: 799px) and (min-height: 481px) {
    .controls {
      gap: var(--space-1);
    }

    .field {
      grid-template-columns: 6.5em minmax(0, 1fr) 56px;
      grid-template-areas: 'label slider value';
      column-gap: var(--space-3);
      align-items: center;
    }

    .val {
      text-align: right;
    }
  }

  @media (max-width: 649px) {
    .controls {
      padding: var(--space-3) var(--space-4) var(--space-2);
    }

    .strip {
      padding-inline: var(--space-4);
    }

    .metrics {
      gap: var(--space-1) var(--space-4);
    }
  }

  /* The narrowest phones: the strip stays one row, so it never covers more of the controls. */
  @media (max-width: 359px) {
    .strip {
      gap: var(--space-2);
      padding-inline: var(--space-3);
    }

    .metrics {
      gap: var(--space-3);
    }

    dd {
      font-size: var(--text-nav);
    }

    /* The button keeps its name ("Open data table"); only the visible word goes. */
    .strip :global(.btn .label) {
      display: none;
    }
  }

  /* Landscape phone: model left, controls right, all of it within one short screen (M4). */
  @media (max-height: 480px) {
    .body {
      grid-template-columns: minmax(0, 1fr) minmax(230px, 300px);
    }

    /* The page scrolls to the card anyway on a short screen; a sticky strip would cover the
       model until then. At the card’s bottom it is in view together with the controls. */
    .strip {
      position: static;
    }

    .titlebar {
      min-height: 36px;
    }

    .stage {
      height: auto;
      min-height: 150px;
    }

    .controls {
      gap: 0;
      padding: var(--space-2) var(--space-4);
    }

    .top {
      margin-bottom: 0;
    }

    .field {
      grid-template-columns: 7em minmax(0, 1fr) 52px;
      grid-template-areas: 'label slider value';
      align-items: center;
    }

    .val {
      text-align: right;
    }

    .predict {
      margin-top: var(--space-5);
    }
  }
</style>
