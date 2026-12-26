<script lang="ts">
  // The labels of three words and the question of «it» as arrows; below, what the match of the two
  // gives: a score, a share, and the mix of the contents.
  import { num, short } from '../kit/format'
  import Handle from '../kit/Handle.svelte'
  import Plot from '../kit/Plot.svelte'
  import { View, type Box } from '../kit/view'
  import Arrow from '../vectors/Arrow.svelte'
  import Plane from '../vectors/Grid.svelte'
  import { pair } from '../vectors/pair'
  import { ASKED, KEYS, Q_MAX, VALUES } from './math'
  import type { AttentionModel } from './model.svelte'
  import type { Words } from './words'

  let { model, words }: { model: AttentionModel; words: Words } = $props()

  const scored = $derived(model.scene === 'score')
  /** Equal scores give an exact third, which hundredths cannot write without looking unequal. */
  const even = $derived(model.scores.every((s) => s === model.scores[0]))
  const viewOf = (box: Box) => new View([-2.4, 2.4], [-2.4, 2.4], { left: 0, top: 8, width: box.width, height: Math.max(1, box.height - 16) }, true)
  /** The dot product written out, as it is computed. */
  const work = (i: number) => `${short(model.q[0])}·${short(KEYS[i][0])} + ${short(model.q[1])}·${short(KEYS[i][1])}`.replace(/·(−\d+)/g, '·($1)')
</script>

<Plot label={words.plane}>
  {#snippet children(box)}
    {@const v = viewOf(box)}
    <Plane view={v} />
    {#each KEYS as key, i (i)}
      <Arrow view={v} step={key} tone={2} label={words.names[i]} along={1} side={i === 2 ? -1 : 1} />
    {/each}
    <Arrow view={v} step={model.q} tone={1} held label={words.question} side={-1} along={0.55} />
    <Handle
      view={v}
      x={model.q[0]}
      y={model.q[1]}
      axis="both"
      label={words.tipQuestion}
      value={model.q[0]}
      min={-Q_MAX}
      max={Q_MAX}
      text="q = {pair(model.q)}"
      fresh={!model.touched}
      onmove={(x, y) => model.ask([x, y])}
      onnudge={(dx, dy) => {
        model.ask([model.q[0] + dx * 0.5, model.q[1] + dy * 0.5])
        model.settle()
      }}
      onrelease={() => model.settle()}
    />
  {/snippet}
</Plot>

<div class="board" class:scored>
  <table>
    <thead>
      <tr>
        <th scope="col">{words.word}</th>
        {#if scored}<th scope="col">{words.score}</th>{/if}
        <th scope="col" class="wide">{words.share}</th>
        <th scope="col" class="num">{words.traits[0]}</th>
        <th scope="col" class="num">{words.traits[1]}</th>
      </tr>
    </thead>
    <tbody>
      {#each ASKED as at, i (at)}
        <tr>
          <th scope="row" class="key">{words.names[i]}</th>
          {#if scored}<td class="score"><span class="work">{work(i)} = </span><b>{short(model.scores[i])}</b></td>{/if}
          <td><span class="bar"><i style:width="{model.shares[i]}%"></i></span><b>{even ? '1/3' : num(model.shares[i] / 100, 2)}</b></td>
          <td class="num value">{short(VALUES[i][0])}</td>
          <td class="num value">{short(VALUES[i][1])}</td>
        </tr>
      {/each}
    </tbody>
    <tfoot>
      <tr>
        <th scope="row">{words.fresh}</th>
        {#if scored}<td></td>{/if}
        <td><b class="total">{num(model.shares.reduce((a, b) => a + b, 0) / 100, even ? 0 : 2)}</b></td>
        <td class="num mix">{num(model.mix[0], 1)}</td>
        <td class="num mix">{num(model.mix[1], 1)}</td>
      </tr>
    </tfoot>
  </table>
</div>

<style>
  .board {
    padding: var(--space-2) var(--space-6) var(--space-6);
    container-type: inline-size;
  }

  table {
    width: 100%;
    max-width: 760px;
    margin-inline: auto;
    border-collapse: collapse;
    font-size: 18px;
    font-variant-numeric: tabular-nums;
  }

  th,
  td {
    padding: 6px var(--space-2);
    text-align: start;
    white-space: nowrap;
  }

  thead th {
    color: var(--text-muted);
    font-size: 15px;
    font-weight: var(--weight-regular);
  }

  tbody tr,
  tfoot tr {
    border-top: 1px solid var(--line);
  }

  tbody th,
  tfoot th {
    font-weight: var(--weight-medium);
  }

  .key {
    color: var(--link-2);
  }

  tfoot th,
  .mix {
    color: var(--link-3);
    font-weight: var(--weight-semibold);
  }

  .value {
    color: var(--link-3);
  }

  .num {
    text-align: end;
  }

  .wide {
    width: 40%;
  }

  .bar {
    display: inline-block;
    width: calc(100% - 4.2em);
    height: 10px;
    margin-right: var(--space-2);
    border-radius: var(--radius-xs);
    background: var(--progress-track);
  }

  i {
    display: block;
    height: 100%;
    border-radius: var(--radius-xs);
    background: var(--link-3);
  }

  b {
    color: var(--text-strong);
    font-weight: var(--weight-medium);
  }

  td .work {
    margin-right: 0.35em;
    color: var(--text-muted);
    font-size: 0.85em;
  }

  .total {
    color: var(--text-muted);
    font-weight: var(--weight-regular);
  }

  @container (max-width: 560px) {
    .work {
      display: none;
    }
  }

  @media (max-width: 1099px) {
    .board {
      padding: 0 var(--space-3) var(--space-2);
    }

    table {
      font-size: 14px;
    }

    th,
    td {
      padding: 2px var(--space-1);
    }

    thead th {
      font-size: var(--text-tiny);
    }

    .wide {
      width: 34%;
    }
  }
</style>
