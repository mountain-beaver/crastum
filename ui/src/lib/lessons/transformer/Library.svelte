<script lang="ts">
  // A model that has seen only these lines. What follows the same words is shared out as it was
  // counted: nothing in it asks which line is true.
  import '../kit/kit.css'
  import Dial from '../kit/Dial.svelte'
  import { num } from '../kit/format'
  import { cheeseShare, LINES_MAX } from './math'
  import type { TransformerModel } from './model.svelte'
  import type { Words } from './words'

  let { model, words }: { model: TransformerModel; words: Words } = $props()

  const share = $derived(cheeseShare(model.tales, model.books))
  const lines = $derived([
    ...Array.from({ length: model.tales }, () => ({ from: words.taleLine, end: words.cheese, tale: true })),
    ...Array.from({ length: model.books }, () => ({ from: words.bookLine, end: words.rock, tale: false })),
  ])
</script>

<div class="library">
  <p class="head">{words.library}</p>
  <ul class="lines">
    {#each lines as line, i (i)}
      <li class:tale={line.tale}><small>{line.from}</small><span><span class="prefix">{words.moon}</span> <b>{line.end}</b></span></li>
    {/each}
  </ul>

  <dl>
    <dt class="ask">{words.moon} …</dt>
    {#each [{ name: words.cheese, part: share }, { name: words.rock, part: 1 - share }] as row (row.name)}
      <dd>
        <span>{row.name}</span>
        <span class="bar"><i style:width="{row.part * 100}%"></i></span>
        <b>{num(row.part, 2)}</b>
      </dd>
    {/each}
  </dl>

  <div class="dials">
    <Dial label={words.tales} text={num(model.tales, 0)} value={model.tales} min={0} max={LINES_MAX} step={1} oninput={(n) => model.stock(n, model.books)} />
    <Dial label={words.books} text={num(model.books, 0)} value={model.books} min={0} max={LINES_MAX} step={1} oninput={(n) => model.stock(model.tales, n)} />
  </div>
</div>

<style>
  .library {
    display: flex;
    flex: 1;
    flex-direction: column;
    justify-content: space-between;
    gap: var(--space-4);
    min-height: 0;
    padding: var(--space-6);
    font-variant-numeric: tabular-nums;
  }

  .head {
    color: var(--text-muted);
    font-size: var(--text-small);
    text-align: center;
  }

  .lines {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    grid-auto-rows: max-content;
    align-content: safe center;
    gap: var(--space-2);
    flex: 1;
    min-height: 0;
    margin: 0;
    padding: 0;
    overflow: auto;
    list-style: none;
  }

  li {
    padding: var(--space-2) var(--space-3);
    border: 1px solid var(--line-strong);
    border-radius: var(--radius-md);
    background: var(--surface-raised);
    color: var(--text-strong);
    font-size: 16px;
  }

  .tale {
    border-style: dashed;
    background: transparent;
  }

  small {
    display: block;
    color: var(--text-muted);
    font-size: var(--text-meta);
  }

  li b {
    color: var(--link-1);
  }

  dl {
    width: 100%;
    max-width: 520px;
    margin: 0 auto;
  }

  .ask {
    margin-bottom: var(--space-2);
    color: var(--text-strong);
    font-size: 18px;
  }

  dd {
    display: grid;
    grid-template-columns: 5em minmax(0, 1fr) 3em;
    align-items: center;
    gap: var(--space-3);
    margin: 0 0 var(--space-2);
    color: var(--link-1);
    font-size: 17px;
    font-weight: var(--weight-medium);
  }

  .bar {
    height: 14px;
    border-radius: var(--radius-xs);
    background: var(--progress-track);
  }

  i {
    display: block;
    height: 100%;
    border-radius: var(--radius-xs);
    background: var(--link-1);
  }

  dd b {
    color: var(--text-strong);
  }

  .dials {
    display: flex;
    justify-content: center;
    gap: var(--space-6);
  }

  @media (max-width: 1099px) {
    .library {
      gap: var(--space-1);
      padding: var(--space-2) var(--page-gutter);
    }

    .head,
    small,
    .prefix {
      display: none;
    }

    /* A phone shows how each line ends: the beginning is the same in all and stands below. */
    .lines {
      display: flex;
      flex-wrap: wrap;
      justify-content: center;
      gap: var(--space-1);
    }

    li {
      padding: var(--space-1) var(--space-3);
      font-size: 14px;
    }

    .ask {
      margin-bottom: 0;
      font-size: 14px;
    }

    dd {
      margin-bottom: 0;
      font-size: 14px;
    }

    .dials {
      gap: var(--space-4);
    }
  }
</style>
