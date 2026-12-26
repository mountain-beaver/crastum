<script lang="ts">
  // Halve what is left: the top row is the sorted list, each row under it what one question
  // leaves. The asked cell of a row is one step of work.
  import Handle from '../kit/Handle.svelte'
  import Label from '../kit/Label.svelte'
  import Plot from '../kit/Plot.svelte'
  import { View, type Box } from '../kit/view'
  import './cells.css'
  import { isCompact } from './math'
  import { LONGEST, SHORTEST, type ComplexityModel } from './model.svelte'
  import type { Words } from './words'

  let { model, words }: { model: ComplexityModel; words: Words } = $props()
  /** Rows of the longest list: 20, 10, 5, 3, 2, 1. */
  const MOST = 6

  function place(box: Box) {
    const u = Math.min(34, (box.width - 76) / LONGEST)
    const left = (box.width - u * LONGEST) / 2
    const head = isCompact(box) ? 92 : 170
    const gap = Math.min(110, (box.height - head - 6) / MOST)
    // A wide stage: cells as tall as cards, with air between the rows.
    const h = isCompact(box) ? gap - 6 : Math.min(68, gap * 0.68)
    const view = new View([0, LONGEST], [0, 1], { left, top: head, width: u * LONGEST, height: h })
    return { u, left, head, gap, h, view }
  }
</script>

<Plot label={words.halveLabel} controls>
  {#snippet children(box)}
    {@const p = place(box)}
    {#each model.halves as left, row (row)}
      {@const y = p.head + row * p.gap}
      {@const asked = row < model.halves.length - 1 ? Math.floor((left - 1) / 2) : -1}
      {#each { length: left } as _, i (i)}
        <rect class={i === asked ? 'cx-work' : 'cx-name'} x={p.left + i * p.u + 1} {y} width={p.u - 2} height={p.h} rx="2" />
      {/each}
      <Label x={p.left + left * p.u + 10} y={y + p.h / 2 + 5} text={String(left)} anchor="start" quiet />
    {/each}
    {#if model.n >= 4}
      <path class="cx-was" d="M{p.left + Math.ceil(model.n / 2) * p.u} {p.head - 6}v{p.h + 12}" />
    {/if}
    <Handle
      view={p.view}
      x={model.n}
      y={1 + 16 / p.h}
      tone={1}
      label={words.length}
      value={model.n}
      min={SHORTEST}
      max={LONGEST}
      text={words.names(model.n)}
      fresh={!model.touched}
      onmove={(x) => model.resize(x)}
      onnudge={(dx) => model.resize(model.n + dx)}
    />
  {/snippet}
</Plot>
