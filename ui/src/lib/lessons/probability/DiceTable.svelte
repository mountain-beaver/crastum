<script lang="ts">
  // The 36 pairs of two dice as a table the learner marks. One stop for Tab, arrows inside it.
  import { Button } from '../../ui'
  import { num } from '../kit/format'
  import Readout from '../kit/Readout.svelte'
  import { CELLS, faces, sumOf } from './math'
  import type { ChanceModel } from './model.svelte'
  import type { Words } from './words'

  let { model, words }: { model: ChanceModel; words: Words } = $props()

  let width = $state(0)
  let height = $state(0)
  /** The cell that Tab reaches. */
  let at = $state(0)
  let table: HTMLElement | undefined = $state()

  const top = $derived(height > 420 ? 108 : 62)
  /** A header line and six rows, with the name of the first die above them. */
  const cell = $derived(Math.max(24, Math.min(56, Math.floor((width - 64) / 7), Math.floor((height - top - 36) / 7))))

  const STEPS: Readonly<Record<string, number>> = { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -6, ArrowDown: 6 }

  function keydown(e: KeyboardEvent) {
    const step = STEPS[e.key]
    if (!step || e.ctrlKey || e.metaKey || e.altKey) return
    e.preventDefault()
    const next = at + step
    // Left and right stay in the row.
    if (next < 0 || next > 35 || (Math.abs(step) === 1 && Math.floor(next / 6) !== Math.floor(at / 6))) return
    at = next
    table?.querySelector<HTMLElement>(`[data-cell="${next}"]`)?.focus()
  }
</script>

<div class="dice" bind:clientWidth={width} bind:clientHeight={height}>
  <Readout label={words.marked} value="{num(model.marked.size, 0)}/36" tone={3} />
  <div class="table" style:--cell="{cell}px" style:margin-top="{top}px">
    <p class="across" aria-hidden="true">{words.firstDie}</p>
    <p class="down" aria-hidden="true">{words.secondDie}</p>
    <div class="cells" role="group" aria-label={words.dice} bind:this={table}>
      <span aria-hidden="true"></span>
      {#each { length: 6 } as _, i (i)}<span class="face" aria-hidden="true">{i + 1}</span>{/each}
      {#each CELLS as c (c)}
        {@const [a, b] = faces(c)}
        {#if a === 1}<span class="face" aria-hidden="true">{b}</span>{/if}
        <button
          type="button"
          data-cell={c}
          tabindex={c === at ? 0 : -1}
          aria-pressed={model.marked.has(c)}
          aria-label={words.cell(a, b)}
          onkeydown={keydown}
          onfocus={() => (at = c)}
          onclick={() => model.mark(c)}
        >
          {model.marked.has(c) ? sumOf(c) : ''}
        </button>
      {/each}
    </div>
  </div>

  <!-- After the table: the keyboard comes to the pairs first. -->
  <div class="clear">
    <Button size="sm" aria-disabled={model.marked.size ? undefined : 'true'} onclick={() => model.clearMarks()}>{words.clear}</Button>
  </div>
</div>

<style>
  .dice {
    position: relative;
    display: flex;
    flex: 1;
    flex-direction: column;
    align-items: center;
    min-height: 0;
    overflow: hidden;
  }

  .clear {
    position: absolute;
    top: var(--space-6);
    right: var(--space-6);
  }

  .clear :global(.btn[aria-disabled='true']) {
    opacity: 0.45;
    cursor: default;
  }

  .table {
    display: grid;
    grid-template-columns: 18px auto;
    column-gap: var(--space-2);
  }

  .across,
  .down {
    color: var(--text-muted);
    font-size: var(--text-small);
    text-align: center;
  }

  .across {
    grid-column: 2;
    padding-left: var(--cell);
    line-height: 20px;
  }

  .down {
    grid-column: 1;
    align-self: center;
    padding-top: var(--cell);
    writing-mode: vertical-rl;
    transform: rotate(180deg);
  }

  .cells {
    display: grid;
    grid-template: repeat(7, var(--cell)) / repeat(7, var(--cell));
    gap: 2px;
  }

  .face {
    align-self: center;
    color: var(--text-strong);
    font-size: var(--text-small);
    font-weight: var(--weight-medium);
    text-align: center;
  }

  button {
    padding: 0;
    border: 1px solid var(--line-strong);
    border-radius: var(--radius-md);
    background: var(--surface-raised);
    color: var(--text-strong);
    font-size: var(--text-small);
    font-weight: var(--weight-medium);
    font-variant-numeric: tabular-nums;
    cursor: pointer;
  }

  button[aria-pressed='true'] {
    border: 2px solid var(--link-1);
    background: var(--link-1);
    color: var(--surface-sunken);
  }

  button:focus-visible {
    outline: 2px solid var(--focus-ring);
    outline-offset: 1px;
  }

  @media (hover: hover) {
    button:hover {
      border-color: var(--link-1);
    }
  }

  @media (max-width: 1099px) {
    .clear {
      top: var(--space-2);
      right: var(--page-gutter);
    }
  }
</style>
