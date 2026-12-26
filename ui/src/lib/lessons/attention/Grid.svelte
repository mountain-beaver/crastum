<script lang="ts">
  // Who takes from whom, the whole sentence at once. Closing the future empties everything above
  // the diagonal, and each row shares itself out anew among what is left.
  import '../kit/kit.css'
  import { Segmented } from '../../ui'
  import { num } from '../kit/format'
  import { PIECES, row, writing } from './math'
  import type { AttentionModel } from './model.svelte'
  import type { Words } from './words'

  let { model, words, sentence }: { model: AttentionModel; words: Words; sentence: readonly string[] } = $props()

  let width = $state(0)
  let height = $state(0)
  let controls = $state(0)
  let buttons: HTMLButtonElement[] = $state([])

  const table = $derived(sentence.map((_, i) => (model.masked ? writing(i) : row(i, 'big'))))

  /** The names over the columns lean to the right; their height and overhang follow the longest. */
  const LEAN = (58 * Math.PI) / 180
  const l = $derived.by(() => {
    const narrow = width < 600
    const label = Math.max(92, Math.min(210, width * 0.28))
    const longest = Math.max(...sentence.map((s) => s.length)) * (narrow ? 5.8 : 8.2)
    const head = Math.ceil(longest * Math.sin(LEAN)) + 16
    const lean = longest * Math.cos(LEAN)
    const across = (width - label - 8 - lean * 0.7) / PIECES
    const down = (height - controls - head - 8) / PIECES
    const cellW = Math.max(18, Math.min(80, across))
    const cellH = Math.max(18, Math.min(72, down))
    const left = Math.max(2, (width - label - cellW * PIECES - lean) / 2)
    const top = Math.max(head, head + (height - controls - head - cellH * PIECES) / 2)
    return { narrow, label, cellW, cellH, x: left + label, y: top }
  })

  function key(e: KeyboardEvent, i: number) {
    const step = e.key === 'ArrowDown' ? 1 : e.key === 'ArrowUp' ? -1 : 0
    if (!step) return
    e.preventDefault()
    const next = Math.max(0, Math.min(PIECES - 1, i + step))
    model.pick(next)
    buttons[next]?.focus()
  }
</script>

<div class="grid" bind:clientWidth={width} bind:clientHeight={height} role="group" aria-label={words.grid}>
  <svg {width} {height} aria-hidden="true">
    {#each sentence as name, j (j)}
      <text class="head" class:narrow={l.narrow} transform="translate({l.x + l.cellW * (j + 0.5)} {l.y - 8}) rotate(-58)">{name}</text>
    {/each}
    {#each table as shares, i (i)}
      {#each shares as share, j (j)}
        {@const x = l.x + l.cellW * j}
        {@const y = l.y + l.cellH * i}
        {@const shut = model.masked && j > i}
        <rect class="cell" class:shut x={x + 1.5} y={y + 1.5} width={l.cellW - 3} height={l.cellH - 3} rx="4" />
        {#if shut}
          <path class="cross" d="M{x + l.cellW / 2 - 4} {y + l.cellH / 2 - 4}l8 8m0 -8l-8 8" />
        {:else}
          <rect class="part" x={x + 1.5} y={y + 1.5} width={l.cellW - 3} height={l.cellH - 3} rx="4" opacity={0.06 + Math.min(0.94, share / 75)} />
          {#if i === model.word && l.cellW >= 40}
            <text class="n" x={x + l.cellW / 2} y={y + l.cellH / 2 + 5}>{num(share / 100, 2)}</text>
          {/if}
        {/if}
      {/each}
    {/each}
    <rect class="chosen" x={l.x} y={l.y + l.cellH * model.word} width={l.cellW * PIECES} height={l.cellH} rx="5" />
  </svg>
  {#each sentence as name, i (i)}
    <button
      bind:this={buttons[i]}
      type="button"
      class:asking={i === model.word}
      style:top="{l.y + l.cellH * i + 1}px"
      style:left="{l.x - l.label}px"
      style:width="{l.label - 6}px"
      style:height="{l.cellH - 2}px"
      aria-pressed={i === model.word}
      onclick={() => model.pick(i)}
      onkeydown={(e) => key(e, i)}>{name}</button
    >
  {/each}

  <div class="model-controls" bind:clientHeight={controls}>
    <span class="name">{words.sight}</span>
    <Segmented
      label={words.sight}
      options={[
        { value: 'all', label: words.all },
        { value: 'back', label: words.back },
      ]}
      value={model.masked ? 'back' : 'all'}
      onchange={(v) => model.mask(v === 'back')}
    />
  </div>
</div>

<style>
  .grid {
    position: relative;
    flex: 1;
    min-height: 0;
    overflow: hidden;
  }

  svg {
    position: absolute;
    inset: 0;
    display: block;
    pointer-events: none;
  }

  .head {
    fill: var(--text-muted);
    font-size: 16px;
  }

  .cell {
    fill: var(--surface-raised);
  }

  .shut {
    fill: none;
    stroke: var(--line);
  }

  .part {
    fill: var(--link-3);
  }

  .cross {
    fill: none;
    stroke: var(--text-muted);
    stroke-width: 1.5;
    stroke-linecap: round;
  }

  .n {
    fill: var(--text-strong);
    stroke: var(--surface-sunken);
    stroke-width: 3;
    paint-order: stroke;
    font-size: 16px;
    font-weight: var(--weight-medium);
    font-variant-numeric: tabular-nums;
    text-anchor: middle;
  }

  .chosen {
    fill: none;
    stroke: var(--link-1);
    stroke-width: 2;
  }

  button {
    position: absolute;
    overflow: hidden;
    padding: 0 var(--space-2);
    border: 0;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--text);
    font-size: 18px;
    text-align: end;
    white-space: nowrap;
    cursor: pointer;
  }

  button:focus-visible {
    outline: 2px solid var(--focus-ring);
    outline-offset: -2px;
  }

  .asking {
    color: var(--link-1);
    font-weight: var(--weight-semibold);
  }

  .model-controls {
    justify-content: center;
    gap: var(--space-3);
  }

  .name {
    color: var(--text-muted);
    font-size: var(--text-small);
  }

  @media (max-width: 1099px) {
    button {
      padding: 0 var(--space-1);
      font-size: 13px;
    }
  }

  /* By the width of the stage, not of the window: the estimate above counts on it. */
  .narrow {
    font-size: 11px;
  }

  /* One line of controls on a phone: the two answers say it themselves. */
  @media (max-width: 599px) {
    .name {
      display: none;
    }
  }

  @media (hover: hover) {
    button:hover {
      background: var(--hover);
    }
  }
</style>
