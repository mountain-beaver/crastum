<script lang="ts">
  // Ten links with one local rate: how much slope reaches each of them from the end.
  import Label from '../kit/Label.svelte'
  import Plot from '../kit/Plot.svelte'
  import { tiny } from './format'
  import { after, LINKS, survives } from './math'
  import type { BackModel } from './model.svelte'
  import type { Words } from './words'

  let { model, words }: { model: BackModel; words: Words } = $props()

  const bars = $derived(Array.from({ length: LINKS + 1 }, (_, i) => after(model.rate, LINKS - i)))
  /** The end is 1; the window of half to double always fits. */
  const top = $derived(Math.max(2, bars[0]))
  const arrived = $derived(survives(model.rate))
</script>

<Plot label={words.chain} controls>
  {#snippet children(box)}
    {@const step = (box.width - 24) / (LINKS + 1)}
    {@const floor = box.height - 24}
    {@const tall = Math.max(20, floor - 34)}
    {@const x = (i: number) => 12 + step * (i + 0.5)}
    {@const py = (v: number) => floor - (v / top) * tall}
    <g aria-hidden="true">
      <path class="floor" d="M12 {floor}H{box.width - 12}" />
      <rect class="window" class:met={arrived} x={x(0) - step / 2 + 2} y={py(2)} width={step - 4} height={py(0.5) - py(2)} rx="4" />
      {#each bars as v, i (i)}
        <rect class="bar" x={x(i) - step * 0.3} y={Math.min(py(v), floor - 1.5)} width={step * 0.6} height={Math.max(1.5, floor - py(v))} rx="2" />
        {#if step >= 46 || i === 0 || i === LINKS}
          <Label x={x(i)} y={py(v) - 8} text={tiny(v)} tone={2} within={box.width} />
        {/if}
      {/each}
    </g>
    <Label x={x(0)} y={floor + 18} text={words.start} within={box.width} quiet />
    <Label x={x(LINKS)} y={floor + 18} text={words.end} within={box.width} quiet />
    <Label x={box.width / 2} y={18} text={words.each(tiny(model.rate))} tone={3} within={box.width} />
  {/snippet}
</Plot>

<style>
  .floor {
    fill: none;
    stroke: var(--line-strong);
    stroke-width: 1.5;
  }

  .bar {
    fill: var(--link-2);
  }

  .window {
    fill: none;
    stroke: var(--text-muted);
    stroke-width: 1.5;
    stroke-dasharray: 4 4;
  }

  .window.met {
    stroke: var(--success);
    stroke-width: 2;
  }
</style>
