<script lang="ts">
  // One look at each: a row in no order, the sought name somewhere in it. Every cell up to it has
  // been looked at. One handle moves the name, the other makes the row longer.
  import Handle from '../kit/Handle.svelte'
  import Label from '../kit/Label.svelte'
  import Plot from '../kit/Plot.svelte'
  import { View, type Box } from '../kit/view'
  import './cells.css'
  import { isCompact } from './math'
  import { LONGEST, SHORTEST, type ComplexityModel } from './model.svelte'
  import type { Words } from './words'

  let { model, words }: { model: ComplexityModel; words: Words } = $props()
  const FIRST = 8

  function place(box: Box) {
    const u = Math.min(34, (box.width - 40) / LONGEST)
    const left = (box.width - u * LONGEST) / 2
    const h = isCompact(box) ? (box.height < 240 ? 30 : Math.min(76, box.height - 196)) : Math.min(220, box.height * 0.28)
    // On the lowest stage the label over the name still has to clear the count.
    const top = isCompact(box) ? Math.max(122, box.height * 0.42) : box.height * 0.32
    const view = new View([0, LONGEST], [0, 1], { left, top, width: u * LONGEST, height: h })
    return { u, left, h, top, view }
  }
</script>

<Plot label={words.rowLabel} controls>
  {#snippet children(box)}
    {@const p = place(box)}
    {@const ghost = p.top + p.h + (isCompact(box) ? 44 : 76)}
    {#each { length: model.n } as _, i (i)}
      <rect class={i + 1 === model.at ? 'cx-other' : i < model.looks ? 'cx-work' : 'cx-name'} x={p.left + i * p.u + 1} y={p.top} width={p.u - 2} height={p.h} rx="2" />
    {/each}
    <Label x={p.left + (model.at - 0.5) * p.u} y={p.top - 48} text={words.sought} tone={3} within={box.width} />
    <Handle
      view={p.view}
      x={model.at - 0.5}
      y={1 + 22 / p.h}
      tone={3}
      label={words.place}
      value={model.at}
      min={1}
      max={model.n}
      text={words.placeText(model.at, model.n)}
      fresh={!model.touched}
      onmove={(x) => model.hide(x + 0.5)}
      onnudge={(dx) => model.hide(model.at + dx)}
    />
    <Handle
      view={p.view}
      x={model.n}
      y={-20 / p.h}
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
    <Label x={p.left} y={p.top + p.h + 25} text={words.names(model.n)} tone={1} anchor="start" within={box.width} />
    {#if model.n > FIRST}
      <rect class="cx-was" x={p.left} y={ghost} width={FIRST * p.u} height="10" />
      <Label x={p.left} y={ghost + 27} text={words.worst(FIRST)} tone={3} anchor="start" within={box.width} />
    {/if}
  {/snippet}
</Plot>
