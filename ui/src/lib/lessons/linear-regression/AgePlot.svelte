<script lang="ts">
  // The children, the line through them and whatever the scene adds: its hands, its two knobs,
  // the children that can be moved, or the years past the data.
  import Axes from '../kit/Axes.svelte'
  import { num, short } from '../kit/format'
  import Handle from '../kit/Handle.svelte'
  import Label from '../kit/Label.svelte'
  import Line from '../kit/Line.svelte'
  import Plot from '../kit/Plot.svelte'
  import { View, type Box } from '../kit/view'
  import { START } from '../types'
  import { at, CHILDREN, MIDDLE, OLDEST, realHeight } from './math'
  import { AGE_MIN, CHILD_MAX, CHILD_MIN, END_MAX, END_MIN, LEFT_MAX, LEFT_X, MIDDLE_MAX, RIGHT_X, TARGETS, type LineModel } from './model.svelte'
  import Points from './Points.svelte'
  import type { Words } from './words'

  let { model, words }: { model: LineModel; words: Words } = $props()

  const scene = $derived(model.scene)
  const line = $derived(model.line)
  const far = $derived(scene === 'beyond' || (scene === START && model.guessed))
  const asked = $derived(scene === START ? 30 : model.age)
  const f = (x: number) => at(line, x)
  /** The two movable children are drawn by their handles. */
  const plain = $derived(scene === 'best' ? model.points.filter((_, i) => i !== MIDDLE && i !== OLDEST) : model.points)
  const later = $derived(Array.from({ length: Math.max(0, model.age - AGE_MIN) }, (_, i) => AGE_MIN + 1 + i))

  const viewOf = (box: Box) => new View(model.curve.x, model.curve.y, box)
</script>

<Plot label={words.plot} controls>
  {#snippet children(box)}
    {@const v = viewOf(box)}
    <!-- The axis of ages lies at the foot of the plot, with room for its numbers. -->
    {@const floor = v.iy(box.height - 24)}
    <Axes view={v} x={words.ageAxis} y={words.heightAxis} {floor} every={70} />

    <Line d={v.path(f, [scene === 'knobs' ? 0 : v.x[0], far ? 11 : v.x[1]])} width={3.5} />
    {#if far}<Line d={v.path(f, [11, v.x[1]])} width={3} dashed />{/if}
    <Points view={v} points={plain} r={box.width < 500 && far ? 3.5 : 5.5} model={scene === 'lay' || scene === 'best' ? f : undefined} />

    {#if scene === 'lay'}
      {#each [['left', LEFT_X, words.leftHand], ['right', RIGHT_X, words.rightHand]] as const as [side, x, label] (side)}
        <circle class="grip" cx={v.sx(x)} cy={v.sy(model.end(x))} r="15" />
        <Handle
          view={v}
          {x}
          y={model.end(x)}
          tone="ink"
          {label}
          value={model.end(x)}
          min={END_MIN}
          max={side === 'left' ? LEFT_MAX : END_MAX}
          text={words.cm(short(model.end(x), 1))}
          axis="y"
          fresh={!model.touched}
          onmove={(_, y) => model.moveEnd(side, y)}
          onnudge={(dx, dy) => model.nudgeEnd(side, dx || dy)}
        />
      {/each}
    {:else if scene === 'knobs'}
      {@const [x0, y0] = [v.sx(6), v.sy(f(6))]}
      {@const [x1, y1] = [v.sx(7), v.sy(f(7))]}
      {#each TARGETS as [x, y] (x)}
        <circle class="target" cx={v.sx(x)} cy={v.sy(y)} r="10" />
        <!-- Above and to the left: a line through the ring runs below that corner. -->
        <Label x={v.sx(x) - 12} y={v.sy(y) - 8} text={words.target(short(y))} anchor="end" within={box.width} quiet />
      {/each}
      <Line d="M{x0} {y0}H{x1}" width={2} />
      <Line d="M{x1} {y0}V{y1}" tone={2} width={5} />
      <Label x={x1 + 10} y={(y0 + y1) / 2 + 14} text={words.rise(short(line.k, 1))} tone={2} anchor="start" within={box.width} />
      <circle class="start" cx={v.sx(0)} cy={v.sy(line.b)} r="7" />
      <!-- Under its point, unless the numbers of the axis or the lower target are there. -->
      <Label x={v.sx(0) + 12} y={v.sy(line.b) + (line.b > 105 || v.sy(line.b) + 26 > box.height - 24 ? -12 : 22)} text={words.atZero(short(line.b))} tone={3} anchor="start" within={box.width} />
    {:else if scene === 'best'}
      {#each [['middle', MIDDLE, words.middleChild], ['oldest', OLDEST, words.oldestChild]] as const as [which, i, label] (which)}
        {@const x = CHILDREN[i][0]}
        <Line d="M{v.sx(x)} {v.sy(model[which])}V{v.sy(f(x))}" tone={1} width={3} />
        <circle class="grip" cx={v.sx(x)} cy={v.sy(model[which])} r="15" />
        <Handle
          view={v}
          {x}
          y={model[which]}
          tone="ink"
          {label}
          value={model[which]}
          min={CHILD_MIN}
          max={which === 'middle' ? MIDDLE_MAX : CHILD_MAX}
          text={words.cm(short(model[which]))}
          axis="y"
          fresh={!model.touched}
          onmove={(_, y) => model.moveChild(which, y)}
          onnudge={(dx, dy) => model.nudgeChild(which, dx || dy)}
        />
      {/each}
    {/if}

    {#if far}
      {@const x = v.sx(asked)}
      {@const ly = v.sy(f(asked))}
      <Line d="M{x} {ly}V{v.sy(floor)}" width={1.5} dashed faint />
      {#if scene === 'beyond'}
        {#each later as a (a)}
          <circle class="real" cx={v.sx(a)} cy={v.sy(realHeight(a))} r={box.width < 500 ? 3 : 4} />
        {/each}
        {@const ry = v.sy(realHeight(asked))}
        {#if asked > AGE_MIN}<Line d="M{x} {ly}V{ry}" tone={1} width={4} />{/if}
        {#if asked > AGE_MIN}
          <Label x={x + 4} y={Math.min(ry + 24, box.height - 44)} text={words.really(num(realHeight(asked), 0))} anchor="start" within={box.width} quiet />
        {/if}
      {/if}
      <circle class="start" cx={x} cy={ly} r="6" />
      <Label x={x - 6} y={ly - 14} text={words.lineSays(num(f(asked), 0))} anchor="end" within={box.width} />
      <Label x={x} y={v.sy(floor) - 8} text={words.years(asked)} within={box.width} />
    {/if}
  {/snippet}
</Plot>

<style>
  .target {
    fill: none;
    stroke: var(--text-strong);
    stroke-width: 2;
    stroke-dasharray: 4 4;
  }

  /* What can be taken hold of, told apart from a data point. */
  .grip {
    fill: none;
    stroke: var(--text-muted);
    stroke-width: 1.5;
  }

  .start {
    fill: var(--text-strong);
    stroke: var(--surface-sunken);
    stroke-width: 2;
  }

  .real {
    fill: var(--surface-sunken);
    stroke: var(--text-strong);
    stroke-width: 2;
  }
</style>
