<script lang="ts">
  // The last piece of two sentences with the same words in another order. It starts from its own
  // numbers and adds what it takes, one piece after another: two ways across the plane.
  import { Segmented } from '../../ui'
  import Label from '../kit/Label.svelte'
  import Plot from '../kit/Plot.svelte'
  import { View, type Box } from '../kit/view'
  import Arrow from '../vectors/Arrow.svelte'
  import Grid from '../vectors/Grid.svelte'
  import { pair } from '../vectors/pair'
  import { sub } from '../vectors/plane'
  import { apart, endOf, ORDERS, path } from './math'
  import type { TransformerModel } from './model.svelte'
  import type { Words } from './words'

  let { model, words }: { model: TransformerModel; words: Words } = $props()

  const ways = $derived(ORDERS.map((o) => path(o, model.placed)))
  const same = $derived(apart(endOf(ORDERS[0], model.placed), endOf(ORDERS[1], model.placed)) < 1e-6)
  const phrase = (o: readonly number[]) => o.map((w) => words.sum[w]).join(' ')

  /** The window holds both ways, as large as the room allows. */
  const all = $derived(ways.flat())
  const span = (n: 0 | 1) => [Math.min(...all.map((p) => p[n])) - 0.35, Math.max(...all.map((p) => p[n])) + 0.35] as const
  const viewOf = (box: Box) => new View(span(0), span(1), { left: 0, top: 6, width: box.width, height: Math.max(1, box.height - 12) }, true)
</script>

<Plot label={words.plane}>
  {#snippet children(box)}
    {@const v = viewOf(box)}
    <Grid view={v} />
    {#each ways as way, n (n)}
      {#each ORDERS[n] as w, i (i)}
        <Arrow view={v} from={way[i]} step={sub(way[i + 1], way[i])} tone={3} width={n ? 2.5 : 4} dashed={n === 1} label={apart(way[i], way[i + 1]) > 0.3 ? words.sum[w] : undefined} side={n ? 1 : -1} />
      {/each}
    {/each}
    <circle class="own" aria-hidden="true" cx={v.sx(ways[0][0][0])} cy={v.sy(ways[0][0][1])} r="7" />
    <Label x={v.sx(ways[0][0][0]) + 12} y={v.sy(ways[0][0][1]) + 5} text={words.sum[3]} tone={1} anchor="start" within={box.width} />
    {#each ways as way, n (n)}
      {@const end = way[way.length - 1]}
      <circle class="end" aria-hidden="true" cx={v.sx(end[0])} cy={v.sy(end[1])} r="7" />
      {#if !same}<Label x={v.sx(end[0])} y={v.sy(end[1]) + (end[1] >= ways[1 - n][ways[0].length - 1][1] ? -14 : 24)} text={String(n + 1)} within={box.width} />{/if}
    {/each}
  {/snippet}
</Plot>

<div class="board">
  <ul>
    {#each ORDERS as o, n (n)}
      <li>
        <span class="key" class:second={n === 1} aria-hidden="true"></span>
        <span class="name">{n + 1}. «{phrase(o)}»</span>
        <b>{pair(endOf(o, model.placed), 2)}</b>
      </li>
    {/each}
  </ul>
  <div class="foot">
    <Segmented
      label={words.placesGroup}
      options={[
        { value: 'on', label: words.withPlaces },
        { value: 'off', label: words.without },
      ]}
      value={model.placed ? 'on' : 'off'}
      onchange={(v) => model.place(v === 'on')}
    />
    <p>{same ? words.same : words.different}</p>
  </div>
</div>

<style>
  .own {
    fill: var(--link-1);
    stroke: var(--surface-sunken);
    stroke-width: 2;
  }

  .end {
    fill: var(--link-3);
    stroke: var(--surface-sunken);
    stroke-width: 2;
  }

  .board {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--space-3);
    padding: var(--space-3) var(--space-6) var(--space-5);
    font-variant-numeric: tabular-nums;
  }

  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  li {
    display: grid;
    grid-template-columns: 28px auto auto;
    align-items: center;
    gap: var(--space-3);
    font-size: 16px;
  }

  .key {
    border-top: 4px solid var(--link-3);
  }

  .second {
    border-top: 3px dashed var(--link-3);
  }

  b {
    color: var(--link-3);
    font-weight: var(--weight-semibold);
    white-space: nowrap;
  }

  .foot {
    display: flex;
    align-items: center;
    gap: var(--space-4);
  }

  p {
    min-width: 9.5em;
    color: var(--text-strong);
    font-size: var(--text-small);
  }

  @media (max-width: 1099px) {
    .board {
      gap: var(--space-1);
      padding: var(--space-1) var(--page-gutter) var(--space-2);
    }

    li {
      gap: var(--space-2);
      font-size: 13px;
    }
  }
</style>
