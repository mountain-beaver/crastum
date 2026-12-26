<script lang="ts">
  // The walk forwards and back: drag the right edge of the time and see where you are.
  import Axes from '../kit/Axes.svelte'
  import { short } from '../kit/format'
  import Handle from '../kit/Handle.svelte'
  import Label from '../kit/Label.svelte'
  import Plot from '../kit/Plot.svelte'
  import { View, type Box } from '../kit/view'
  import { place, SPAN, TURN, walk, walked } from './math'
  import type { IntegralModel } from './model.svelte'
  import Signed from './Signed.svelte'
  import type { Words } from './words'

  let { model, words }: { model: IntegralModel; words: Words } = $props()
  const b = $derived(model.b)
  const back = $derived(walked(b) - place(Math.min(b, TURN)))

  function layout(box: Box) {
    const road = box.height < 340 ? 66 : 110
    const graph = new View([0, 7.7], [-8.8, 6], { ...box, top: 4, height: box.height - road })
    const x = (m: number) => 24 + ((m + 13) / 18) * (box.width - 48)
    return { graph, x, y: box.height - road / 2 + 4 }
  }
</script>

<Plot label={words.walk}>
  {#snippet children(box)}
    {@const { graph: v, x, y } = layout(box)}
    <Axes view={v} x={words.time} y={words.speed} clear={v.sx(b)} />
    <Signed view={v} to={b} />
    <g class:amount={box.height >= 340}>
      {#if b >= 1.2}
        <Label x={v.sx(Math.min(b, TURN) * 0.34)} y={v.sy(1) + 4} text="+{short(place(Math.min(b, TURN)), 1)}" tone={3} />
      {/if}
      {#if b >= 3.2}
        <Label x={v.sx(TURN + (b - TURN) * 0.68)} y={v.sy(walk(b) * 0.28) + 4} text="−{short(back, 1)}" tone={3} />
      {/if}
    </g>
    <Handle
      view={v}
      x={b}
      y={0}
      tone={1}
      label={words.rightEdge}
      value={b}
      min={0}
      max={SPAN}
      text={words.saidWalk(short(b, 1), short(place(b), 2), short(walked(b), 2))}
      fresh={!model.touched}
      onmove={(to) => model.edge(to)}
      onnudge={(dx, dy) => {
        model.edge(model.b + (dx || dy) * 0.1)
        model.settleEdge()
      }}
      onrelease={() => model.settleEdge()}
    />

    <path class="road" d="M{x(-13)} {y}H{x(5)}" />
    <path class="start" d="M{x(0)} {y - 9}v18" />
    <path class="trip" d="M{x(0)} {y}H{x(place(b))}" />
    <circle class="you" cx={x(place(b))} cy={y} r="8" />
    <Label x={x(0)} y={y + 22} text={words.start} quiet />
    <Label x={24} y={y - 14} text={words.walkedAll(short(walked(b), 2))} anchor="start" quiet />
  {/snippet}
</Plot>

<style>
  /* The size of an area, read over its fill or its stripes. */
  .amount :global(text) {
    stroke-width: 8;
    font-size: 20px;
  }

  .road,
  .start,
  .trip {
    fill: none;
    stroke-linecap: round;
  }

  .road {
    stroke: var(--line-strong);
    stroke-width: 4;
  }

  .start {
    stroke: var(--text-muted);
    stroke-width: 2;
  }

  .trip {
    stroke: var(--link-3);
    stroke-width: 4;
  }

  .you {
    fill: var(--link-3);
    stroke: var(--surface-sunken);
    stroke-width: 2;
  }
</style>
