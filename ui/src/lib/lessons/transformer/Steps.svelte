<script lang="ts">
  // The middle stages of the loop as a picture: two numbers of a piece are a point on a plane, and
  // whatever is added to it is an arrow. First the place, then attention, then the small network.
  import { num } from '../kit/format'
  import Label from '../kit/Label.svelte'
  import Plot from '../kit/Plot.svelte'
  import { View, type Box, type Span } from '../kit/view'
  import Arrow from '../vectors/Arrow.svelte'
  import Grid from '../vectors/Grid.svelte'
  import type { Vec } from '../vectors/plane'
  import { PLACES, WORDS, type Run } from './math'
  import { placeNames } from './names'
  import type { Words } from './words'

  /** Stage 1: words and places. 2: what the last piece takes. 3: its whole way through the layer. */
  let { stage, read, run, words }: { stage: number; read: readonly number[]; run: Run; words: Words } = $props()

  const last = $derived(run.starts[run.starts.length - 1])
  const own = $derived(words.pieces[read[read.length - 1]])

  /** Every point of every text that can be written, so the plane stays put. The way of one point is
      short and gets a closer look. */
  const spans = $derived.by((): [Span, Span] => {
    if (stage < 3) return [[-3.6, 3.2], [-3.5, 3.4]]
    const [xs, ys] = [0, 1].map((k) => [last[k], run.middle[k], run.end[k]])
    return [[Math.min(...xs) - 0.7, Math.max(...xs) + 0.7], [Math.min(...ys) - 0.5, Math.max(...ys) + 0.5]]
  })
  const viewOf = (box: Box) => new View(...spans, { left: 0, top: 4, width: box.width, height: Math.max(1, box.height - 8) }, true)

  /** Names of arrows stay outside the bend of the way. */
  const side = $derived(run.attention[0] * run.added[1] - run.attention[1] * run.added[0] > 0 ? -1 : 1)
  const between = (a: Vec, b: Vec, t: number): Vec => [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]

  /** Points with a name, and what their names keep clear of. */
  function named(v: View) {
    const at = ([x, y]: Vec) => ({ x: v.sx(x), y: v.sy(y) })
    const parts = [0.2, 0.4, 0.6, 0.8, 1]
    if (stage === 3) {
      const marks = [...parts.map((t) => between(last, run.middle, t)), ...parts.map((t) => between(run.middle, run.end, t))].map(at)
      return placeNames([{ ...at(last), text: own }], marks, v.box.width).map((place) => ({ ...place, text: own }))
    }
    const names = run.starts.map((start, i) => {
      const word = words.pieces[read[i]]
      return { ...at(start), text: stage === 2 ? `${word} ${num(run.shares[i] / 100, 2)}` : word }
    })
    const marks = stage === 1 ? read.map((piece) => WORDS[piece]) : parts.map((t) => between(last, run.middle, t))
    return placeNames(names, marks.map(at), v.box.width).map((place, i) => ({ ...place, text: names[i].text }))
  }
</script>

<Plot label={words.steps}>
  {#snippet children(box)}
    {@const v = viewOf(box)}
    {@const names = named(v)}
    <Grid view={v} />
    {#if stage === 1}
      {#each read as piece, i (i)}
        <circle class="word" aria-hidden="true" cx={v.sx(WORDS[piece][0])} cy={v.sy(WORDS[piece][1])} r="5" />
        <Arrow view={v} from={WORDS[piece]} step={PLACES[i]} tone={2} width={3} held />
      {/each}
    {:else if stage === 2}
      {#each run.starts as [x, y], i (i)}
        {#if i < read.length - 1 && run.shares[i] > 0}
          <path class="taken" aria-hidden="true" d="M{v.sx(x)} {v.sy(y)}L{v.sx(last[0])} {v.sy(last[1])}" stroke-width={1 + run.shares[i] / 10} />
        {/if}
      {/each}
    {/if}

    {#if stage === 3}
      <Arrow view={v} from={last} step={run.attention} tone={3} label={words.stages[2]} {side} />
      <Arrow view={v} from={run.middle} step={run.added} tone={3} label={words.stages[3]} {side} />
      <circle class="dot" aria-hidden="true" cx={v.sx(last[0])} cy={v.sy(last[1])} r="6" />
      <Label {...names[0]} within={box.width} />
    {:else}
      {#if stage === 2}<Arrow view={v} from={last} step={run.attention} tone={3} />{/if}
      {#each run.starts as [x, y], i (i)}
        <circle class="dot" class:asks={stage === 2 && i === read.length - 1} aria-hidden="true" cx={v.sx(x)} cy={v.sy(y)} r="7" />
      {/each}
      {#each names as name, i (i)}
        <Label {...name} within={box.width} />
      {/each}
    {/if}
  {/snippet}
</Plot>

<style>
  .word {
    fill: var(--surface-sunken);
    stroke: var(--text-muted);
    stroke-width: 2;
  }

  .dot {
    fill: var(--text-strong);
    stroke: var(--surface-sunken);
    stroke-width: 2;
  }

  .taken {
    stroke: var(--link-3);
    stroke-linecap: round;
    opacity: 0.45;
  }

  .asks {
    stroke: var(--link-3);
    stroke-width: 3;
  }
</style>
