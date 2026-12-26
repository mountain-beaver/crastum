<script lang="ts">
  // One knob: the curve of the loss, the ball on it, its slope and the next step on the axis.
  import Axes from '../kit/Axes.svelte'
  import { num } from '../kit/format'
  import Handle from '../kit/Handle.svelte'
  import Label from '../kit/Label.svelte'
  import Line from '../kit/Line.svelte'
  import Plot from '../kit/Plot.svelte'
  import { View, type Box } from '../kit/view'
  import { START } from '../types'
  import type { DescentModel } from './model.svelte'
  import type { Words } from './words'

  let { model, words }: { model: DescentModel; words: Words } = $props()
  const uid = $props.id()

  const f = $derived(model.curve.f)
  const sizing = $derived(model.scene === 'size')
  const landscape = $derived(model.scene === START || model.scene === 'valleys')
  /** A long jump flies straight; a short one follows the ground. */
  const height = $derived.by(() => {
    const { path, step, play, here } = model
    if (!sizing || path.length < 2) return f(here)
    const i = Math.min(step, path.length - 2)
    return f(path[i]) + (f(path[i + 1]) - f(path[i])) * Math.min(1, play.at - i)
  })
  const visited = $derived(model.path.slice(0, model.step + 1))

  const viewOf = (box: Box) => new View(model.curve.x, model.curve.y, box)

  /** A piece of the tangent of a fixed length in pixels. */
  function tangent(v: View, half: number) {
    const k = -(model.slope * (v.box.height / (v.y[1] - v.y[0]))) / (v.box.width / (v.x[1] - v.x[0]))
    const dx = half / Math.hypot(1, k)
    const [x, y] = [v.sx(model.here), v.sy(height)]
    // Its upper end: the words stand there, on the side where the curve is not.
    return { d: `M${x - dx} ${y - k * dx}L${x + dx} ${y + k * dx}`, x: x + (k < 0 ? dx : -dx), y: y - Math.abs(k * dx), k }
  }

  function chords(v: View): string {
    return visited.map((w, i) => `${i ? 'L' : 'M'}${v.sx(w)} ${v.sy(f(w))}`).join('') + (model.play.running ? `L${v.sx(model.here)} ${v.sy(height)}` : '')
  }
</script>

<Plot label={words.curve} controls>
  {#snippet children(box)}
    {@const v = viewOf(box)}
    {@const bx = v.sx(model.here)}
    {@const by = v.sy(height)}
    {@const floor = v.sy(0)}
    {@const t = tangent(v, 62)}
    {@const ground = v.path(f)}
    {@const sight = 74 + (1 - model.fog.value) * Math.hypot(box.width, box.height)}
    <defs>
      <radialGradient id="{uid}-g"><stop offset="0.45" stop-color="currentColor" /><stop offset="1" stop-color="currentColor" stop-opacity="0" /></radialGradient>
      <mask class="sight" id="{uid}-fog" maskUnits="userSpaceOnUse" x="0" y="0" width={box.width} height="4000">
        {#if model.fog.value > 0}<circle cx={bx} cy={by} r={sight} fill="url(#{uid}-g)" />{:else}<rect width={box.width} height="4000" fill="currentColor" />{/if}
      </mask>
    </defs>

    <g mask="url(#{uid}-fog)">
      {#if landscape}<path class="ground" d="{ground}V4000H0Z" />{/if}
      {#if !landscape}<Axes view={v} x="w" y={sizing ? words.loss : undefined} numbers={sizing ? 'both' : 'x'} grid={sizing} clear={bx} />{/if}
      <Line d={ground} width={3.5} />
    </g>

    {#if model.fog.value < 0.4 && model.scene === START}
      <Label x={v.sx(-2.05)} y={v.sy(-0.02)} text={words.deepest} within={box.width} grounded />
      <Label x={v.sx(1.95)} y={v.sy(1.12)} text={words.otherValley} within={box.width} quiet grounded />
    {/if}

    {#if sizing && visited.length > 1}<Line d={chords(v)} tone={3} width={2} />{/if}
    {#each visited as w, i (i)}
      <circle class="was" cx={v.sx(w)} cy={v.sy(f(w))} r="4" />
    {/each}

    {#if !landscape && !model.escaped && by < floor - 14}
      <Line d="M{bx} {by}V{floor}" tone={1} width={2} dashed />
      {@const nx = v.sx(model.next)}
      {#if !model.play.running && Math.abs(nx - bx) > 12}
        <Line d="M{bx} {floor}H{nx}" tone={3} width={4} arrow />
        {@const tight = Math.abs(nx - bx) < 48}
        <Label x={tight ? bx + Math.sign(nx - bx) * 10 : (bx + nx) / 2} y={floor - 12} text={words.step} tone={3} anchor={!tight ? 'middle' : nx > bx ? 'start' : 'end'} within={box.width} />
      {/if}
      <Label x={bx} y={floor + 19} text={words.knobAt(num(model.here, sizing ? 2 : 1))} tone={1} within={box.width} />
    {/if}

    {#if by > -30}
      <Line d={t.d} tone={2} width={4} />
      {#if model.fog.value === 0 || model.scene !== START}
        {@const flat = Math.abs(t.k) < 0.2}
        <!-- In a narrow valley there is room only in the ground below. -->
        {@const below = flat && landscape && Math.abs(model.here) > 1.2}
        <Label x={flat ? bx : t.x + (t.k < 0 ? -14 : 14)} y={Math.max(18, below ? by + 32 : flat ? by - 22 : t.y + 2)} text={words.slope(num(model.slope, 1))} tone={2} anchor={flat ? 'middle' : t.k < 0 ? 'end' : 'start'} within={box.width} grounded={below} />
      {/if}
    {/if}

    <Handle
      view={v}
      x={model.here}
      y={height}
      label={words.knob}
      value={model.here}
      min={-3.1}
      max={3.1}
      text={words.knobAt(num(model.here, 1))}
      fresh={!model.touched && model.scene !== START}
      disabled={model.scene === START}
      onmove={(x) => model.drag(x)}
      onnudge={(dx, dy) => model.nudge(dx || dy)}
      onrelease={model.scene === 'rule' ? undefined : () => model.run()}
    />
  {/snippet}
</Plot>

<style>
  /* Opaque means visible, whatever the colour. */
  .sight {
    mask-type: alpha;
  }

  .ground {
    fill: var(--surface-raised);
  }

  .was {
    fill: var(--link-1);
    opacity: 0.5;
  }
</style>
