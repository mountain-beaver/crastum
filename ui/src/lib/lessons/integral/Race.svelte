<script lang="ts">
  // Two speeds over ten seconds and the two runners below. After the guess the gap between the
  // lines is filled: what one gains and the other wins back.
  import Axes from '../kit/Axes.svelte'
  import { short } from '../kit/format'
  import Label from '../kit/Label.svelte'
  import Line from '../kit/Line.svelte'
  import Plot from '../kit/Plot.svelte'
  import { View, type Box } from '../kit/view'
  import { region } from './area'
  import Hatch from './Hatch.svelte'
  import { ANNA_GAINS, anna, annaAt, BORIS_GAINS, boris, borisAt, EQUAL, RACE } from './math'
  import type { IntegralModel } from './model.svelte'
  import type { Words } from './words'

  let { model, words }: { model: IntegralModel; words: Words } = $props()
  const uid = $props.id()
  const t = $derived(Math.min(RACE, model.play.at))
  const finished = $derived(model.guessed && t >= RACE)

  function layout(box: Box) {
    const track = box.height < 340 ? 84 : 140
    const graph = new View([0, 10.8], [0, 7.6], { left: 0, top: 8, width: box.width, height: box.height - track - 34 })
    const road = (m: number) => 72 + (m / 42) * (box.width - 72 - 52)
    const lane = (i: number) => box.height - track + (box.height < 340 ? 34 : 50) + i * (box.height < 340 ? 36 : 52)
    return { graph, road, lane }
  }
</script>

<Plot label={words.race}>
  {#snippet children(box)}
    {@const { graph: v, road, lane } = layout(box)}
    <Hatch id="{uid}-hatch" />
    <Axes view={v} x={words.time} y={words.speed} />
    {#if model.guessed}
      <path class="gain" d={region(v, anna, 0, Math.min(t, EQUAL), boris)} />
      <path fill="url(#{uid}-hatch)" d={region(v, boris, EQUAL, t, anna)} />
    {/if}
    <Line d={v.path(anna, [0, RACE])} tone={2} width={3.5} />
    <Line d={v.path(boris, [0, RACE])} tone={2} width={3.5} dashed />
    <Label x={v.sx(1.6)} y={v.sy(4) - 12} text={words.anna} tone={2} />
    <Label x={v.sx(1.6)} y={v.sy(boris(1.6)) + 28} text={words.boris} tone={2} />
    {#if finished}
      <g class:amount={box.height >= 340}>
        <Label x={v.sx(2)} y={v.sy(3) + 8} text="+{words.m(short(ANNA_GAINS))}" tone={3} grounded />
        <Label x={v.sx(9)} y={v.sy(4.7)} text="+{words.m(short(BORIS_GAINS))}" tone={3} />
      </g>
    {/if}

    {#each [{ name: words.anna, at: annaAt(t) }, { name: words.boris, at: borisAt(t) }] as runner, i (i)}
      {@const y = lane(i)}
      <path class="lane" d="M{road(0)} {y}H{road(42)}" />
      <path class="line" d="M{road(0)} {y - 9}v18" />
      <Label x={road(0) - 10} y={y + 5} text={runner.name} anchor="end" quiet />
      <circle class="runner" class:second={i === 1} cx={road(runner.at)} cy={y} r="8" />
      {#if finished}
        <Label x={road(runner.at)} y={y - 14} text={words.m(short(runner.at))} tone={3} />
      {/if}
    {/each}
  {/snippet}
</Plot>

<style>
  /* The size of an area, read over its fill or its stripes. */
  .amount :global(text) {
    stroke-width: 8;
    font-size: 20px;
  }

  .gain {
    fill: var(--link-3);
    fill-opacity: 0.45;
  }

  .lane,
  .line {
    fill: none;
  }

  .lane {
    stroke: var(--line-strong);
    stroke-width: 4;
    stroke-linecap: round;
  }

  .line {
    stroke: var(--text-muted);
    stroke-width: 2;
  }

  .runner {
    fill: var(--text-strong);
    stroke: var(--link-2);
    stroke-width: 3;
  }

  .second {
    stroke-dasharray: 4 3;
  }
</style>
