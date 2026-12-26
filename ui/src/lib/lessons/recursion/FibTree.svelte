<script lang="ts">
  // The tree of calls of fib(n): one circle for every call. Calls with the same number are equal
  // branches; with memory a repeated one answers at once and grows nothing.
  import './board.css'
  import { calls, type Node } from './math'
  import { FIB_MAX, FIB_MIN, type RecursionModel } from './model.svelte'
  import type { Words } from './words'

  let { model, words }: { model: RecursionModel; words: Words } = $props()
  let width = $state(0)
  let height = $state(0)

  /** Places of the circles: as wide as the tree without memory, so nothing shifts when it shrinks. */
  const full = $derived(calls(model.n, false))
  const leaves = $derived(Math.max(...full.map((node) => node.x)) + 1)
  const r = $derived(Math.min(height < 420 ? 17 : 26, width / leaves / 2 - 1))
  const px = (node: Node, shown: number) => ((node.x + 0.5) / shown) * width
  const shown = $derived(Math.max(...model.tree.map((node) => node.x)) + 1)
  /** A small tree stays in the middle instead of spreading over the whole width. */
  const span = $derived(model.memory ? Math.min(width, shown * (height < 420 ? 72 : 98)) : width)
  const x = (node: Node) => (width - span) / 2 + (px(node, shown) * span) / width
  const gap = $derived(Math.min(116, (height - 2 * r - 4) / Math.max(1, model.n - 1)))
  const y = (node: Node) => r + 2 + node.depth * gap
  const call = $derived(`fib(${model.n})`)
</script>

<div class="rc-board">
  <div class="head">
    <p class="rc-count"><span>{words.callsCount} <strong>{model.tree.length}</strong></span></p>
    <p class="marked">
      <button type="button" class="rc-small" aria-label={words.markLess} aria-disabled={model.marked === 0} onclick={() => model.mark(model.marked - 1)}>‹</button>
      <span class="times">{words.marked(model.marked, model.times)}</span>
      <button type="button" class="rc-small" aria-label={words.markMore} aria-disabled={model.marked === model.n} onclick={() => model.mark(model.marked + 1)}>›</button>
    </p>
  </div>

  <div class="tree" bind:clientWidth={width} bind:clientHeight={height}>
    {#if width && height}
      <svg {width} {height} viewBox="0 0 {width} {height}" role="img" aria-label={words.treeLabel(model.n)}>
        {#each model.tree as node, i (i)}
          {#if node.parent !== null}
            {@const up = model.tree[node.parent]}
            <path class="branch" class:same={node.n <= model.marked && up.n <= model.marked} d="M{x(up)} {y(up)}L{x(node)} {y(node)}" />
          {/if}
        {/each}
        {#each model.tree as node, i (i)}
          <!-- The buttons above do the same for the keyboard. -->
          <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
          <g class="call" class:same={node.n === model.marked} class:known={node.remembered} onclick={() => model.mark(node.n)}>
            <circle cx={x(node)} cy={y(node)} {r} />
            {#if r >= 7}<text x={x(node)} y={y(node)} style:font-size="{Math.min(r > 17 ? 20 : 15, r * 1.3)}px">{node.n}</text>{/if}
          </g>
        {/each}
      </svg>
    {/if}
  </div>

  <div class="controls">
    <p class="stepper">
      <button type="button" class="rc-small" aria-label={words.less} aria-disabled={model.n === FIB_MIN} title={model.n === FIB_MIN ? words.atLimit(FIB_MIN) : undefined} onclick={() => model.setN(model.n - 1)}>−</button>
      <strong>{call}</strong>
      <button type="button" class="rc-small" aria-label={words.more} aria-disabled={model.n === FIB_MAX} title={model.n === FIB_MAX ? words.atLimit(FIB_MAX) : undefined} onclick={() => model.setN(model.n + 1)}>+</button>
    </p>
    <button type="button" class="memory" aria-pressed={model.memory} onclick={() => model.remember(!model.memory)}>
      <span class="box" aria-hidden="true"></span>{words.memory}
    </button>
  </div>
</div>

<style>
  .rc-board {
    padding-bottom: var(--space-6);
  }

  .head,
  .controls {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
  }

  .marked,
  .stepper {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    color: var(--text-strong);
    font-size: var(--text-small);
    white-space: nowrap;
  }

  .times {
    min-width: 11ch;
    color: var(--link-1);
    font-weight: var(--weight-medium);
    text-align: center;
  }

  .stepper strong {
    min-width: 6ch;
    font-family: var(--font-mono);
    font-weight: var(--weight-medium);
    text-align: center;
  }

  .tree {
    position: relative;
    flex: 1;
    min-height: 0;
    overflow: hidden;
  }

  svg {
    position: absolute;
    inset: 0;
    display: block;
  }

  .branch {
    fill: none;
    stroke: var(--line-strong);
    stroke-width: 1.5;
  }

  .branch.same {
    stroke: var(--link-1);
  }

  .call {
    cursor: pointer;
  }

  circle {
    fill: var(--surface-raised);
    stroke: var(--line-strong);
    stroke-width: 1.5;
  }

  text {
    fill: var(--text-strong);
    font-variant-numeric: tabular-nums;
    text-anchor: middle;
    dominant-baseline: central;
  }

  .same circle {
    fill: var(--link-1);
    stroke: var(--link-1);
  }

  .same text {
    fill: var(--surface-sunken);
    font-weight: var(--weight-semibold);
  }

  .known circle {
    stroke: var(--link-3);
    stroke-width: 3;
    stroke-dasharray: 3 2;
  }

  .memory {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    min-height: 36px;
    padding: 0 var(--space-3);
    border: 1px solid var(--line-strong);
    border-radius: var(--radius-md);
    background: transparent;
    color: var(--text-strong);
    font: inherit;
    font-size: var(--text-small);
    cursor: pointer;
  }

  .memory[aria-pressed='true'] {
    border-color: var(--link-3);
    color: var(--link-3);
  }

  .box {
    width: 12px;
    height: 12px;
    border: 2px solid currentcolor;
    border-radius: 3px;
  }

  [aria-pressed='true'] .box {
    background: currentcolor;
  }

  @media (max-width: 1099px) {
    .rc-board {
      padding-bottom: var(--space-2);
    }
  }
</style>
