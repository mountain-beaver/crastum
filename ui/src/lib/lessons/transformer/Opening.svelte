<script lang="ts">
  // The puzzle: a text and, after the guess, run after run, each adding one piece.
  import { num } from '../kit/format'
  import { OPENING, run } from './math'
  import { STORY, type TransformerModel } from './model.svelte'
  import { sentence, type Words } from './words'

  let { model, words }: { model: TransformerModel; words: Words } = $props()

  const runs = STORY.map((piece, i) => ({ piece, share: run([...OPENING, ...STORY.slice(0, i)]).next[piece] }))
  const shown = $derived(Math.floor(model.play.at))
  const text = $derived([...OPENING, ...STORY.slice(0, shown)])
</script>

<div class="opening">
  <p class="text">{sentence(words.pieces, text)}{#if shown < STORY.length}<span class="gap" aria-hidden="true">?</span>{/if}</p>
  <ol>
    {#each runs as r, i (i)}
      <li class:waiting={i >= shown} aria-hidden={i >= shown}>
        <span class="run">{words.runN(num(i + 1, 0))}</span>
        <span class="box">{words.gives}</span>
        <strong>{words.pieces[r.piece]}</strong>
        <span class="bar"><i style:width="{i < shown ? r.share : 0}%"></i></span>
        <b>{num(r.share / 100, 2)}</b>
      </li>
    {/each}
  </ol>
</div>

<style>
  .opening {
    display: flex;
    flex: 1;
    flex-direction: column;
    justify-content: center;
    gap: var(--space-10);
    min-height: 0;
    padding: var(--space-6);
  }

  .text {
    color: var(--text-strong);
    font-size: clamp(22px, 2.6vw, 34px);
    font-weight: var(--weight-medium);
    line-height: 1.3;
    text-align: center;
  }

  .gap {
    display: inline-block;
    min-width: 2em;
    margin-left: 0.3em;
    border-bottom: 2px solid var(--link-1);
    color: var(--link-1);
    text-align: center;
  }

  ol {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    width: 100%;
    max-width: 560px;
    margin: 0 auto;
    padding: 0;
    list-style: none;
  }

  li {
    display: grid;
    grid-template-columns: auto auto minmax(70px, 1fr) minmax(40px, 1.4fr) auto;
    align-items: center;
    gap: var(--space-3);
    padding: var(--space-3) var(--space-4);
    border-radius: var(--radius-md);
    background: var(--surface-raised);
    font-size: 16px;
    font-variant-numeric: tabular-nums;
  }

  .waiting {
    visibility: hidden;
  }

  .run,
  .box {
    color: var(--text-muted);
    font-size: var(--text-small);
  }

  strong {
    color: var(--link-1);
  }

  .bar {
    height: 10px;
    border-radius: var(--radius-xs);
    background: var(--progress-track);
  }

  i {
    display: block;
    height: 100%;
    border-radius: var(--radius-xs);
    background: var(--link-1);
  }

  b {
    color: var(--text-strong);
    font-weight: var(--weight-medium);
  }

  @media (max-width: 1099px) {
    .opening {
      gap: var(--space-4);
      padding: var(--space-3) var(--page-gutter);
    }

    ol {
      gap: var(--space-2);
    }

    li {
      padding: var(--space-2) var(--space-3);
      font-size: 14px;
    }

    .box {
      display: none;
    }

    li {
      grid-template-columns: auto minmax(64px, 1fr) minmax(40px, 1.4fr) auto;
    }
  }
</style>
