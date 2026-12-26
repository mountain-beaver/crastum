<script lang="ts">
  // The loop opened: the text so far, the five stages, and what the open one holds.
  import { tick } from 'svelte'
  import { Button } from '../../ui'
  import { END } from './math'
  import { CHOOSE, type TransformerModel } from './model.svelte'
  import Stage from './Stage.svelte'
  import type { Words } from './words'

  let { model, words }: { model: TransformerModel; words: Words } = $props()

  let stages: HTMLButtonElement[] = $state([])
  let loop: HTMLElement | undefined = $state()
  const focus = (selector: string) => loop?.querySelector<HTMLElement>(selector)?.focus({ preventScroll: true })

  /** The pressed row is gone: the first stage of the new run takes the focus, or «start over». */
  async function choose(piece: number) {
    model.choose(piece)
    await tick()
    focus(model.ended ? '.act button' : '.stages button')
  }

  /** On the last stage this button is switched off: the focus goes on to the pieces to choose. */
  async function next() {
    model.open(model.stage + 1)
    await tick()
    if (model.stage === CHOOSE) focus('button.row')
  }
</script>

<div class="loop" bind:this={loop} role="group" aria-label={words.loop}>
  <p class="text">
    {#each model.text as piece, i (i)}
      <span class:new={i >= 3} class:stop={piece === END}>{words.pieces[piece]}</span>
    {/each}
    {#if !model.ended}<span class="gap" aria-hidden="true">?</span>{/if}
  </p>

  <div class="stages" role="group" aria-label={words.stagesName}>
    {#each words.stages as name, i (i)}
      <button bind:this={stages[i]} type="button" aria-pressed={model.stage === i} onclick={() => model.open(i)}>{name}</button>
    {/each}
    <svg class="round" viewBox="0 0 24 24" aria-hidden="true"><path d="M5 12a7 7 0 1 0 2.5-5.4M7 2.5v4.5h4.5" /></svg>
  </div>

  <Stage {model} {words} onchoose={(piece) => void choose(piece)} />

  <div class="act">
    {#if model.ended}
      <Button variant="primary" onclick={() => (model.restart(), stages[0]?.focus({ preventScroll: true }))}>{words.again}</Button>
    {:else}
      <Button variant="secondary" disabled={model.stage === CHOOSE} onclick={() => void next()}>{words.next}</Button>
    {/if}
  </div>
</div>

<style>
  .loop {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: var(--space-4);
    min-height: 0;
    padding: var(--space-8) var(--space-6) var(--space-5);
    font-variant-numeric: tabular-nums;
  }

  .text {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: var(--space-2);
  }

  .text span {
    padding: var(--space-1) var(--space-3);
    border-radius: var(--radius-md);
    background: var(--surface-raised);
    color: var(--text-strong);
    font-size: 20px;
  }

  .text .new {
    color: var(--link-1);
  }

  .text .gap {
    min-width: 2.4em;
    border: 1px dashed var(--link-1);
    background: none;
    color: var(--link-1);
    text-align: center;
  }

  .stages {
    display: flex;
    justify-content: center;
    align-items: center;
    gap: 2px;
  }

  .stages button {
    min-height: var(--hit);
    padding: 0 var(--space-3);
    border: 0;
    border-radius: var(--radius-md);
    background: transparent;
    color: var(--text-muted);
    font-size: var(--text-nav);
    cursor: pointer;
  }

  .stages button[aria-pressed='true'] {
    background: var(--surface-raised);
    color: var(--text-strong);
    font-weight: var(--weight-semibold);
  }

  .round {
    flex: none;
    width: 20px;
    height: 20px;
    margin-left: var(--space-2);
    fill: none;
    stroke: var(--text-muted);
    stroke-width: 2;
    stroke-linecap: round;
    stroke-linejoin: round;
  }

  button:focus-visible {
    outline: 2px solid var(--focus-ring);
    outline-offset: 2px;
  }

  .act {
    display: flex;
    justify-content: center;
  }

  @media (max-width: 1099px) {
    .loop {
      gap: var(--space-1);
      padding: var(--space-2) var(--page-gutter);
    }

    .text {
      gap: var(--space-1);
    }

    .text span {
      padding: 0 var(--space-2);
      font-size: 14px;
    }

    .stages button {
      padding: 0 var(--space-1);
      font-size: var(--text-meta);
    }

    .round {
      width: 14px;
      height: 14px;
      margin-left: 0;
    }
  }

  @media (min-width: 1100px) and (min-height: 700px) {
    .text span {
      font-size: 24px;
    }

    .stages button {
      font-size: 16px;
    }
  }

  @media (hover: hover) {
    .stages button:not([aria-pressed='true']):hover {
      color: var(--text);
    }
  }
</style>
