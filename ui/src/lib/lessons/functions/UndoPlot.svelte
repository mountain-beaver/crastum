<script lang="ts">
  // 2x + 1 and the way back: an output goes through the chosen steps and lands on the axis of
  // inputs. When every input comes back, the graph of the way back is the mirror image.
  import Axes from '../kit/Axes.svelte'
  import { short } from '../kit/format'
  import Handle from '../kit/Handle.svelte'
  import Label from '../kit/Label.svelte'
  import Line from '../kit/Line.svelte'
  import Plot from '../kit/Plot.svelte'
  import { View, type Span } from '../kit/view'
  import { back, forward, undoes } from './math'
  import { INPUT_MAX, INPUT_MIN, type FunctionModel } from './model.svelte'
  import type { Words } from './words'

  let { model, words }: { model: FunctionModel; words: Words } = $props()
  const X: Span = [-4.5, 8]
  const Y: Span = [-4.5, 8]
  const y = $derived(forward(model.input))
  const z = $derived(model.chain.length ? back(model.chain, y) : null)
  const right = $derived(undoes(model.chain))
</script>

<Plot label={words.linePlot} controls>
  {#snippet children(box)}
    {@const v = new View(X, Y, box, true)}
    {@const [px, py, ox, zero] = [v.sx(model.input), v.sy(y), v.sx(0), v.sy(0)]}
    {@const row = y < 0 ? -1 : 1}
    <Axes view={v} x="x" clear={px} />
    <Line d={v.path((x) => x)} width={1.5} dashed faint />
    <Label x={v.sx(6.6)} y={v.sy(6.6) + 22} text={words.mirror} anchor="start" within={box.width} quiet />
    <Line d={v.path(forward)} tone={3} width={3.5} />
    <Label x={v.sx(3.2) - 10} y={v.sy(forward(3.2))} text="2x + 1" tone={3} anchor="end" />
    {#if right}
      <Line d={v.path((x) => (x - 1) / 2)} tone={3} width={3} dashed />
      <Label x={v.sx(6.2)} y={v.sy(2.6) + 26} text={words.inverse} tone={3} within={box.width} />
    {/if}

    <Line d="M{px} {zero}V{py}H{ox}" tone={2} width={2.5} />
    <circle class="out" cx={ox} cy={py} r="6" />
    <!-- Near zero the label steps off the axis of inputs, where the handle and its ring are. -->
    <Label x={ox + (y < 0 ? 10 : -10)} y={y < 0 ? Math.max(py + 5, zero + 34) : Math.min(py + 5, zero - 24)} text={words.output(short(y))} tone={2} anchor={y < 0 ? 'start' : 'end'} within={box.width} />

    {#if z !== null}
      <circle class="came" cx={Math.min(box.width - 16, Math.max(16, v.sx(z)))} cy={zero} r="14" />
    {/if}
    <Handle
      view={v}
      x={model.input}
      y={0}
      tone={1}
      label={words.handleInput}
      value={model.input}
      min={INPUT_MIN}
      max={INPUT_MAX}
      text={words.saidRecord(short(model.input), short(y))}
      fresh={!model.touched}
      onmove={(x) => model.take(x)}
      onnudge={(dx, dy) => model.take(model.input + (dx || dy) * 0.5)}
    />
    <Label x={px} y={zero + row * 32 + (row < 0 ? 6 : 0)} text="{words.input} {short(model.input)}" tone={1} within={box.width} />
    {#if z !== null}
      <Label x={Math.abs(z - model.input) < 1e-9 ? px : v.sx(z)} y={zero + row * 50 + (row < 0 ? 6 : 0)} text={words.came(short(z))} tone={1} within={box.width} />
    {/if}
  {/snippet}
</Plot>

<style>
  .out {
    fill: var(--link-2);
    stroke: var(--surface-sunken);
    stroke-width: 2;
  }

  .came {
    fill: none;
    stroke: var(--link-1);
    stroke-width: 2.5;
  }
</style>
