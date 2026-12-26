<script lang="ts">
  // The lesson's inline activity (C2, C3, C7): a scene drawn on a canvas from the topic's sample
  // tables, a slider with play, the readout and an optional data table that follows the same state.
  // Frames are drawn only when something changes: no loop at rest (C2), and the canvas backing
  // store is resized only when its size or the pixel ratio changes (I19).
  import type { Snippet } from 'svelte'
  import { content } from '../../lib/bridge/content'
  import type { Topic } from '../../lib/demo'
  import { t } from '../../lib/i18n'
  import { theme } from '../../lib/theme/theme.svelte'
  import { Icon, IconButton } from '../../lib/ui'
  import { drawScene, readPalette, type Seek } from './draw'
  import { readout, sceneTitle, snap } from './format'
  import type { LessonThread } from './state.svelte'
  import SceneTable from './visuals/SceneTable.svelte'

  interface Props {
    topic: Topic
    thread: LessonThread
    /** Attach the current values to the composer (absent where there is no composer). */
    onattach?: () => void
    /** Extra line in the toolbar (the core check on the sine thread). */
    status?: Snippet
    /** Compact layout for landscape phones (scene beside the conversation). */
    compact?: boolean
    /** Enter on the slider: check the scene as the answer (a scene task is open). */
    onenter?: () => void
    /** The lesson's scene (the GPT prototype): a traced wave, an expand button and its sizes. Practice keeps the plain one. */
    lesson?: boolean
  }

  let { topic, thread, onattach, status, compact = false, onenter, lesson = false }: Props = $props()

  /** The stage is taller (lesson only); the canvas follows its size and draws once more. */
  let expanded = $state(false)

  function onkeydown(e: KeyboardEvent) {
    if (e.key !== 'Enter' || !onenter) return
    e.preventDefault()
    onenter()
  }

  const uid = $props.id()
  /** The name of the scene in the interface language (the topic of a review carries the English one). */
  const added = $derived(topic.id === 'slope' ? thread.shift : 0)
  const title = $derived(sceneTitle(topic.id, added))
  const spec = $derived(content.lesson(topic.id).scene)
  const range = $derived(topic.range)
  /** Value shown in the readout and the table: the slider value on its step. */
  const shown = $derived(snap(thread.value, range.step, range.min, range.max))
  const drawn = $derived(content.sceneState(topic.id, thread.value, thread.shift))
  const settled = $derived(content.sceneState(topic.id, shown, thread.shift))
  const read = $derived(readout(spec, settled, added))
  const readText = $derived(`${read.param} · ${read.output}`)
  const fill = $derived(((shown - range.min) / (range.max - range.min)) * 100)
  const seekable = $derived(
    spec.kind === 'circle' ||
      [range.min, range.max].every((v) => Math.abs(content.sceneState(topic.id, v).point.x - v) < 1e-9),
  )

  let stage: HTMLDivElement | undefined = $state()
  let canvas: HTMLCanvasElement | undefined = $state()
  let size = $state({ w: 0, h: 0, dpr: 1 })
  let seek: Seek | null = null
  let playing = $state(false)
  /** Thread and range Play runs on: a thread switch stops the old thread, not the new one. */
  let run: { thread: LessonThread; range: Topic['range']; discrete: boolean } | null = null
  let raf = 0
  let draws = 0
  let resizes = 0

  // ---------------------------------------------------------------- canvas size and drawing

  $effect(() => {
    if (!stage || !canvas) return
    const el = canvas
    // Compared with a plain copy: this effect must not depend on `size`, which it writes.
    let last = { w: 0, h: 0, dpr: 0 }
    const measure = () => {
      const r = el.getBoundingClientRect()
      const w = Math.round(r.width)
      const h = Math.round(r.height)
      const dpr = Math.min(2, window.devicePixelRatio || 1)
      if (w === last.w && h === last.h && dpr === last.dpr) return
      el.width = Math.max(1, Math.round(w * dpr))
      el.height = Math.max(1, Math.round(h * dpr))
      el.dataset.resizes = String(++resizes)
      last = { w, h, dpr }
      size = last
    }
    const ro = new ResizeObserver(measure)
    ro.observe(stage)
    measure()
    // A move to a screen with another pixel ratio keeps the CSS size: watch the ratio too.
    let mq: MediaQueryList | null = null
    const watchRatio = () => {
      mq?.removeEventListener('change', onRatio)
      mq = window.matchMedia(`(resolution: ${window.devicePixelRatio}dppx)`)
      mq.addEventListener('change', onRatio)
    }
    const onRatio = () => {
      measure()
      watchRatio()
    }
    watchRatio()
    return () => {
      ro.disconnect()
      mq?.removeEventListener('change', onRatio)
    }
  })

  // Redraw on any change of state, size or theme; Svelte batches changes of one task into one run.
  $effect(() => {
    void theme.scheme
    const { w, h, dpr } = size
    const g = canvas?.getContext('2d')
    if (!canvas || !g || w === 0 || h === 0) return
    g.setTransform(dpr, 0, 0, dpr, 0, 0)
    seek = drawScene(g, w, h, spec, drawn, settled, readPalette(theme.scheme), seekable, lesson)
    canvas.dataset.draws = String(++draws)
    canvas.dataset.value = String(drawn.value)
  })

  // Inter may arrive after the first frame: draw the labels again once fonts are ready.
  $effect(() => {
    let alive = true
    void document.fonts?.ready.then(() => {
      if (alive && canvas) size = { ...size }
    })
    return () => {
      alive = false
    }
  })

  // ---------------------------------------------------------------- play (9 s per sweep, sub-step drawing)

  function stop() {
    if (raf) cancelAnimationFrame(raf)
    raf = 0
    playing = false
    const r = run
    run = null
    if (r) r.thread.value = snap(r.thread.value, r.range.step, r.range.min, r.range.max)
  }

  function play() {
    if (playing) return stop()
    playing = true
    const r = { thread, range, discrete: spec.discrete }
    run = r
    const { min, max, step } = r.range
    let x = r.thread.value >= max ? min : r.thread.value
    let last = performance.now()
    const frame = (now: number) => {
      if (run !== r) return
      // At most a quarter second per frame: a suspended tab resumes where it stopped.
      x += (Math.min(250, now - last) * (max - min)) / 9000
      last = now
      if (x > max) x = min + ((x - max) % (max - min))
      // Continuous scenes draw every fraction of a step (I17); whole-number inputs step.
      r.thread.value = r.discrete ? snap(x, step, min, max) : x
      raf = requestAnimationFrame(frame)
    }
    raf = requestAnimationFrame(frame)
  }

  // Stop when the topic or thread changes or the scene unmounts.
  $effect(() => {
    void topic.id
    void thread
    return () => stop()
  })

  function oninput(e: Event) {
    stop()
    thread.value = Number((e.currentTarget as HTMLInputElement).value)
  }

  function reset() {
    stop()
    thread.value = thread.start
    thread.shift = 0
  }

  function seekTo(e: PointerEvent) {
    if (!seek || !canvas) return
    const r = canvas.getBoundingClientRect()
    const v = seek(e.clientX - r.left, e.clientY - r.top)
    if (v === null) return
    stop()
    thread.value = snap(v, range.step, range.min, range.max)
  }

  function onpointerdown(e: PointerEvent) {
    if (!seekable || e.button !== 0) return
    canvas?.setPointerCapture(e.pointerId)
    seekTo(e)
  }

  function onpointermove(e: PointerEvent) {
    if (canvas?.hasPointerCapture(e.pointerId)) seekTo(e)
  }
</script>

<figure class="scene {spec.kind}" class:compact class:lesson class:expanded={expanded && !compact} aria-labelledby="{uid}-title" data-testid="scene" data-topic={topic.id}>
  <div class="bar">
    <h2 class="title" class:quiet={compact && !!status} id="{uid}-title">
      <Icon name="chart-spline" />
      <span class="truncate">{title}</span>
    </h2>
    {#if status}<div class="status">{@render status()}</div>{/if}
    <div class="tools">
      <IconButton
        icon="table"
        label={t('lesson.scene.table')}
        pressed={thread.tableOpen}
        aria-controls={thread.tableOpen ? `${uid}-table` : undefined}
        data-testid="scene-table-toggle"
        onclick={() => (thread.tableOpen = !thread.tableOpen)}
      />
      <IconButton icon="rotate-ccw" label={t('lesson.scene.reset')} data-testid="scene-reset" onclick={reset} />
      {#if onattach}
        <IconButton icon="paperclip" label={t('lesson.scene.attach')} data-testid="scene-attach" onclick={onattach} />
      {/if}
      {#if lesson && !compact}
        <IconButton
          icon={expanded ? 'minimize-2' : 'maximize-2'}
          label={expanded ? t('lesson.scene.reduce') : t('lesson.scene.expand')}
          data-testid="scene-expand"
          onclick={() => (expanded = !expanded)}
        />
      {/if}
    </div>
  </div>

  <!-- The picture is named by its readout; the slider is the accessible control (pointer seeking is a shortcut). -->
  <div class="stage" bind:this={stage} role="img" aria-label={t('lesson.scene.canvas', { scene: title, readout: readText })}>
    <canvas bind:this={canvas} class:seekable aria-hidden="true" data-testid="scene-canvas" {onpointerdown} {onpointermove}></canvas>
  </div>

  <div class="controls">
    <IconButton
      icon={playing ? 'pause' : 'play'}
      label={playing ? t('lesson.scene.pause') : t('lesson.scene.play')}
      class="play"
      data-testid="scene-play"
      onclick={play}
    />
    <input
      class="slider"
      type="range"
      min={range.min}
      max={range.max}
      step={range.step}
      value={shown}
      aria-label={spec.param.name}
      aria-valuetext={readText}
      data-testid="scene-slider"
      style:--fill="{fill}%"
      {oninput}
      {onkeydown}
    />
    <p class="readout" data-testid="scene-readout">
      <span>{read.param}</span><span class="sep" aria-hidden="true">·</span><span>{read.output}</span>
    </p>
  </div>

  {#if thread.tableOpen}
    <div class="table"><SceneTable id="{uid}-table" {topic} {thread} /></div>
  {/if}
</figure>

<style>
  .scene {
    display: flex;
    flex-direction: column;
    margin: 0;
    overflow: hidden;
    border: var(--border) solid var(--line-strong);
    border-radius: var(--radius-lg);
    background: var(--surface);
  }

  .bar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0 var(--space-3);
    min-height: 44px;
    padding: var(--space-1) var(--space-2) var(--space-1) var(--space-4);
    border-bottom: var(--border) solid var(--line);
  }

  .title {
    display: flex;
    flex: 1;
    align-items: center;
    gap: var(--space-2);
    min-width: 0;
    color: var(--text);
    font-size: var(--text-nav);
    font-weight: var(--weight-medium);
    letter-spacing: var(--tracking-nav);
  }

  .title :global(.icon) {
    width: var(--icon);
    height: var(--icon);
    color: var(--plot);
  }

  .status {
    display: flex;
    align-items: center;
    min-width: 0;
  }

  .tools {
    display: flex;
    flex: none;
    gap: 2px;
  }

  .stage {
    position: relative;
    height: clamp(160px, 100dvh - 540px, 280px);
    background: var(--surface-sunken);
  }

  canvas {
    display: block;
    width: 100%;
    height: 100%;
  }

  canvas.seekable {
    cursor: pointer;
    touch-action: pan-y;
  }

  .controls {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr) auto;
    align-items: center;
    gap: var(--space-3);
    padding: var(--space-2) var(--space-4) var(--space-2) var(--space-2);
    border-top: var(--border) solid var(--line);
  }

  .controls :global(.play) {
    border-radius: var(--radius-pill);
    color: var(--text);
  }

  .readout {
    display: flex;
    gap: var(--space-2);
    color: var(--accent-text);
    font-family: var(--font-mono);
    font-size: var(--text-meta);
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }

  .sep {
    color: var(--text-muted);
  }

  /* Slider: filled to the value with the plot colour, thumb with a ground ring. */
  .slider {
    width: 100%;
    height: var(--hit);
    margin: 0;
    background: transparent;
    cursor: pointer;
    appearance: none;
  }

  .slider::-webkit-slider-runnable-track {
    height: 4px;
    border-radius: var(--radius-pill);
    background: linear-gradient(to right, var(--plot) var(--fill), var(--progress-track) var(--fill));
  }

  .slider::-moz-range-track {
    height: 4px;
    border-radius: var(--radius-pill);
    background: linear-gradient(to right, var(--plot) var(--fill), var(--progress-track) var(--fill));
  }

  .slider::-webkit-slider-thumb {
    width: 16px;
    height: 16px;
    margin-top: -6px;
    border: 3px solid var(--surface);
    border-radius: 50%;
    background: var(--plot);
    box-shadow: 0 0 0 1px var(--plot);
    appearance: none;
  }

  .slider::-moz-range-thumb {
    width: 10px;
    height: 10px;
    border: 3px solid var(--surface);
    border-radius: 50%;
    background: var(--plot);
    box-shadow: 0 0 0 1px var(--plot);
  }

  .slider:focus-visible {
    outline-offset: 0;
    border-radius: var(--radius-sm);
  }

  /* The lesson's scene (GPT prototype): rounder card, sunken ground, a round Play on the accent. */
  .lesson {
    border-radius: var(--radius-2xl);
    background: var(--surface-sunken);
  }

  .lesson .bar {
    min-height: 0;
    padding: 5px var(--space-3) 4px var(--space-4);
  }

  .lesson .title {
    font-size: var(--text-small);
    font-weight: var(--weight-semibold);
  }

  .lesson .stage {
    height: clamp(190px, 23dvh, 312px);
  }

  .lesson.expanded .stage {
    height: clamp(280px, 46dvh, 460px);
  }

  .lesson canvas.seekable {
    cursor: grab;
  }

  .lesson canvas.seekable:active {
    cursor: grabbing;
  }

  .lesson .controls {
    background: var(--surface);
    padding: var(--space-2) var(--space-4) var(--space-2) var(--space-2);
  }

  .lesson .controls :global(.play) {
    background: var(--accent-soft);
    color: var(--accent-text);
  }

  .table {
    padding: var(--space-3) var(--space-4) var(--space-4);
    border-top: var(--border) solid var(--line);
  }

  @media (pointer: coarse) {
    .slider::-webkit-slider-thumb {
      width: 22px;
      height: 22px;
      margin-top: -9px;
    }

    .slider::-moz-range-thumb {
      width: 16px;
      height: 16px;
    }
  }

  /* Narrow: the core check and the readout get their own lines, so the title and the slider
     keep their width (M9). */
  @media (max-width: 649px) {
    /* Circle scenes are limited by width on phones: the stage follows the circle's size. */
    .circle .stage {
      height: clamp(150px, 34vw + 40px, 220px);
    }

    .graph .stage {
      height: clamp(160px, 50vw, 220px);
    }

    .lesson.circle .stage,
    .lesson.graph .stage {
      height: clamp(170px, 46vw, 220px);
    }

    .lesson.expanded .stage {
      height: clamp(240px, 80vw, 340px);
    }

    .status {
      order: 3;
      flex-basis: 100%;
      padding-bottom: var(--space-2);
    }

    .controls {
      grid-template-columns: auto minmax(0, 1fr);
      row-gap: 0;
      padding-right: var(--space-3);
    }

    .readout {
      grid-column: 1 / -1;
      padding: 0 0 var(--space-1) var(--space-2);
    }
  }

  /* Landscape phone: the scene sits beside the conversation and fills the height. */
  .compact .stage,
  .lesson.compact .stage,
  .lesson.compact.expanded .stage {
    height: max(110px, 100dvh - var(--header-h) - 196px);
  }

  .compact .bar {
    flex-wrap: nowrap;
    min-height: 0;
    padding-left: var(--space-3);
  }

  .compact .status {
    flex: 1;
    order: 0;
    flex-basis: auto;
    padding: 0;
  }

  /* Landscape: the core check takes the title's place; the figure keeps its name. */
  .title.quiet {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }

  .compact .controls {
    grid-template-columns: auto minmax(0, 1fr);
    row-gap: 0;
    padding: 0 var(--space-3) 0 var(--space-1);
  }

  .compact .readout {
    grid-column: 1 / -1;
    padding: 0 0 var(--space-2) var(--space-2);
  }
</style>
