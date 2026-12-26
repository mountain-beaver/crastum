<script lang="ts">
  // The one picture of the lesson: the sentence, a row for each word (score above, share below) and
  // the whole cut into the four shares, on which words are drawn.
  import { num, short } from '../kit/format'
  import Handle from '../kit/Handle.svelte'
  import Plot from '../kit/Plot.svelte'
  import { View, type Box } from '../kit/view'
  import { softmax } from './math'
  import { BASE, HIGH, LOW, type SoftmaxModel } from './model.svelte'
  import type { Words } from './words'

  interface Props {
    model: SoftmaxModel
    words: Words
    /** What the controls take beyond the foot of the plot. */
    extra: number
  }

  let { model, words, extra }: Props = $props()

  const GHOST = softmax(BASE)
  const draggable = $derived(model.scene === 'shares' || model.scene === 'difference' || model.scene === 'temperature')
  /** A share is never quite nothing and never quite all, and must not be written so. */
  const percent = (share: number) => words.percent(share < 0.001 ? `<${num(0.1, 1)}` : share > 0.999 ? `>${num(99.9, 1)}` : num(share * 100, 1))

  let names: SVGTextElement[] = $state([])
  let widest = $state(0)
  $effect(() => {
    void words
    widest = Math.max(0, ...names.map((el) => el?.getComputedTextLength?.() ?? 0))
  })

  function layout(box: Box) {
    const wide = box.width >= 500 && box.height >= 520
    const side = wide ? 32 : 12
    // The widest word decides where the bars begin, also with enlarged letters.
    const name = Math.max(wide ? 104 : 72, widest + 10)
    const value = wide ? 108 : 64
    const head = wide ? 112 : 60
    const foot = wide ? 104 : 48
    const free = box.height - extra - head - foot - (wide ? 8 : 2)
    const row = Math.max(30, Math.min(wide ? 148 : 70, free / 4))
    // A tall stage keeps the rows together and shares what is left above and below.
    const top = head + Math.max(0, (free - row * 4) / 2)
    const left = side + name
    const width = Math.max(40, box.width - left - value - side)
    const view = new View([LOW, model.top.value], [0, 4], { left, top, width, height: row * 4 })
    return {
      wide,
      side,
      top,
      row,
      view,
      left,
      width,
      right: box.width - side,
      full: box.width - 2 * side,
      /** Middle lines of the score bar and of the share bar in row i. */
      score: (i: number) => top + row * (i + 0.3),
      part: (i: number) => top + row * (i + 0.7),
      middle: (i: number) => top + row * (i + 0.5),
      thick: Math.max(10, Math.min(34, row * 0.24)),
      whole: top + row * 4 + (wide ? 34 : 14),
      tall: wide ? 30 : 14,
    }
  }

  /** The four parts of the whole bar, left to right. */
  function parts(full: number, side: number) {
    let from = 0
    return model.shares.map((share) => {
      const part = { x: side + from * full, width: share * full }
      from += share
      return part
    })
  }
</script>

<Plot label={words.picture} controls={model.scene !== 'start'}>
  {#snippet children(box)}
    {@const g = layout(box)}
    {@const zero = g.view.sx(0)}
    <g class:wide={g.wide}>
      <g aria-hidden="true">
        <text class="sentence" x={g.side} y={g.wide ? 44 : 22}>
          {words.sentence}
          <tspan class:blank={model.taken === null}>{model.taken === null ? '…' : `${words.next[model.taken]}.`}</tspan>
        </text>
        {#if model.scene === 'difference'}
          <text class="note tone-2" x={g.side} y={g.wide ? 74 : 40}>{words.ratio(num(model.ratio, 2))}</text>
        {:else if model.scene === 'temperature'}
          <text class="note quiet" x={g.side} y={g.wide ? 74 : 40}>{words.outline}</text>
        {:else if model.scene === 'start' && model.added.value > 0}
          <text class="note tone-1" x={g.side} y={g.wide ? 74 : 40}>{words.added(short(model.added.value, 0))}</text>
        {/if}

        <text class="column tone-1" x={g.right} y={g.top - 2} text-anchor="end">
          {words.score}<tspan class="and" dx="6">/</tspan><tspan class="tone-2 second" dx="6">{words.share}</tspan>
        </text>
        <path class="zero" d="M{zero} {g.top + 4}V{g.top + g.row * 4 - 4}" />
        <text class="tick" x={zero} y={g.top - 2} text-anchor="middle">0</text>

        {#each words.next as word, i (i)}
          {@const x = g.view.sx(model.shown[i])}
          <text class="word" bind:this={names[i]} x={g.side} y={g.middle(i) + (model.counts ? (g.wide ? -5 : -3) : 5)}>{word}</text>
          {#if model.counts}
            <text class="count" x={g.side} y={g.middle(i) + (g.wide ? 17 : 13)}>{words.times(model.counts[i])}</text>
          {/if}
          <text class="value tone-1" x={g.right} y={g.score(i) + 5} text-anchor="end">{short(model.shown[i], 1)}</text>
          <path class="track" d="M{g.left} {g.score(i)}h{g.width}" />
          <rect class="score tone-1" x={Math.min(zero, x)} y={g.score(i) - g.thick * 0.2} width={Math.max(2, Math.abs(x - zero))} height={g.thick * 0.4} rx="2" />
          <rect class="share tone-2" x={g.left} y={g.part(i) - g.thick / 2} width={Math.max(2, model.shares[i] * g.width)} height={g.thick} rx="3" />
          {#if model.scene === 'temperature'}
            <rect class="ghost" x={g.left} y={g.part(i) - g.thick / 2} width={Math.max(2, GHOST[i] * g.width)} height={g.thick} rx="3" />
          {/if}
          <text class="percent tone-2" x={g.right} y={g.part(i) + 5} text-anchor="end">{percent(model.shares[i])}</text>
        {/each}

        {#each parts(g.full, g.side) as part, i (i)}
          <rect class="whole tone-2 n{i}" x={part.x + 1} y={g.whole} width={Math.max(1, part.width - 2)} height={g.tall} rx="3" />
          {#if part.width > words.next[i].length * (g.wide ? 9 : 7) + 6}
            <text class="under" x={part.x + part.width / 2} y={g.whole + g.tall + (g.wide ? 20 : 13)} text-anchor="middle">{words.next[i]}</text>
          {/if}
        {/each}
        {#if model.points.length}
          <path class="points" d={model.points.map((u) => `M${(g.side + u * g.full).toFixed(1)} ${g.whole - 3}v-${g.wide ? 14 : 7}`).join('')} />
        {:else if g.wide}
          <text class="column quiet" x={g.side} y={g.whole - 10}>{words.whole}</text>
        {/if}
      </g>

      {#if draggable}
        {#each words.next as word, i (i)}
          <Handle
            view={g.view}
            x={model.scores[i]}
            y={g.view.iy(g.score(i))}
            tone={1}
            label={words.scoreOf(word)}
            value={model.scores[i]}
            min={LOW}
            max={HIGH}
            text={short(model.scores[i], 1)}
            fresh={!model.touched && i === 0}
            onmove={(x) => model.setScore(i, x)}
            onnudge={(dx, dy) => {
              model.setScore(i, model.scores[i] + (dx || dy) * 0.5)
              model.settle()
            }}
            onrelease={() => model.settle()}
          />
        {/each}
      {/if}
    </g>
  {/snippet}
</Plot>

<style>
  text {
    fill: var(--text-strong);
    font-size: 13px;
    font-variant-numeric: tabular-nums;
  }

  .sentence {
    font-size: 15px;
    font-weight: var(--weight-medium);
  }

  .blank {
    fill: var(--text-muted);
  }

  .note,
  .percent,
  .value {
    fill: var(--tone);
    font-weight: var(--weight-medium);
  }

  .note.quiet,
  .column.quiet,
  .under,
  .tick {
    fill: var(--text-muted);
  }

  .column {
    fill: var(--tone, var(--text-muted));
    font-size: 12px;
  }

  .column .and {
    fill: var(--text-muted);
  }

  .column .second {
    fill: var(--tone);
  }

  .word {
    font-size: 14px;
    font-weight: var(--weight-medium);
  }

  .count {
    fill: var(--text-muted);
    font-size: 12px;
  }

  .wide .sentence {
    font-size: 24px;
  }

  .wide .note {
    font-size: 17px;
  }

  .wide .word {
    font-size: 19px;
  }

  .wide .percent {
    font-size: 24px;
  }

  .wide .value {
    font-size: 19px;
  }

  .wide .column,
  .wide .tick,
  .wide .count,
  .wide .under {
    font-size: 16px;
  }

  path {
    fill: none;
  }

  .zero {
    stroke: var(--line-strong);
    stroke-width: 1.5;
  }

  .track {
    stroke: var(--line);
  }

  .score,
  .share,
  .whole {
    fill: var(--tone);
  }

  .whole.n1 {
    opacity: 0.74;
  }

  .whole.n2 {
    opacity: 0.52;
  }

  .whole.n3 {
    opacity: 0.34;
  }

  .ghost {
    fill: none;
    stroke: var(--text-strong);
    stroke-width: 1.5;
    stroke-dasharray: 4 4;
  }

  .points {
    stroke: var(--text-strong);
    stroke-width: 1;
  }
</style>
