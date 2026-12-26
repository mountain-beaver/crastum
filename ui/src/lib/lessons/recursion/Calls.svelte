<script lang="ts">
  // A function that calls itself, and the calls that wait. Parts of the code are buttons: the
  // number it starts with and the step (where it stops), or the two writing lines (the way back).
  import './board.css'
  import { DEPTH } from './math'
  import { FROM_MAX, FROM_MIN, type RecursionModel } from './model.svelte'
  import type { Words } from './words'

  let { model, words }: { model: RecursionModel; words: Words } = $props()
  const program = $derived(model.program)
  const last = $derived(model.now.last)
  const full = $derived(model.ended && model.traced.full)
  /** The writing line that has just run. */
  const wrote = $derived(last?.kind === 'write' ? (last.after ? 'after' : 'before') : null)
  /** The function of the lesson; names in the code are not translated. */
  const call = (argument: number | string) => `count(${String(argument).replace('-', '−')})`
</script>

<div class="rc-board">
  <div class="code">
    <p>{`${call('n')}:`}</p>
    <p class="in stop" class:now={last?.kind === 'stop'}>{words.stopLine}</p>
    {#if model.scene === 'back'}
      <button type="button" class="in line" class:now={wrote === 'before'} aria-pressed={program.before} aria-label={words.writeBefore} onclick={() => model.edit({ before: !program.before })}>{words.write}</button>
      <p class="in">{call('n − 1')}</p>
      <button type="button" class="in line" class:now={wrote === 'after'} aria-pressed={program.after} aria-label={words.writeAfter} onclick={() => model.edit({ after: !program.after })}>{words.write}</button>
    {:else}
      <p class="in">
        {'count(n −'}
        <button type="button" class="rc-small" aria-label={words.stepLine(program.step)} onclick={() => model.edit({ step: program.step === 1 ? 2 : 1 })}>{program.step}</button>
        {')'}
      </p>
      <p class="from">
        <span>{words.startWith}</span>
        <button type="button" class="rc-small" aria-label={words.less} aria-disabled={program.start === FROM_MIN} title={program.start === FROM_MIN ? words.atLimit(FROM_MIN) : undefined} onclick={() => model.edit({ start: program.start - 1 })}>−</button>
        <strong>{call(program.start)}</strong>
        <button type="button" class="rc-small" aria-label={words.more} aria-disabled={program.start === FROM_MAX} title={program.start === FROM_MAX ? words.atLimit(FROM_MAX) : undefined} onclick={() => model.edit({ start: program.start + 1 })}>+</button>
      </p>
    {/if}
  </div>

  <div class="stack">
    <p class="label">{words.calls}</p>
    <ol>
      <!-- The room for calls: every place of it is seen, taken or not. -->
      {#each { length: DEPTH } as _, i (i)}
        {@const n = model.now.waiting[i]}
        {@const top = i === model.now.waiting.length - 1}
        <li class:free={n === undefined} class:top class:stopped={top && last?.kind === 'stop'} style:--deep={i}>
          {#if n !== undefined}{call(n)}{#if !top}<span class="waits">{words.waits}</span>{/if}{/if}
        </li>
      {/each}
      {#if full}<li class="over" style:--deep={DEPTH}>{call(program.start - DEPTH * program.step)}</li>{/if}
    </ol>
  </div>

  <div class="out">
    {#if model.scene === 'back'}
      <p class="label">{words.written}</p>
      <p class="written">{model.now.written.join(' ')}</p>
    {/if}
    <p class="verdict" class:bad={full} role="status">{full ? words.full : model.ended ? words.ended : ''}</p>
  </div>
</div>

<style>
  .rc-board {
    display: grid;
    grid-template: auto minmax(0, 1fr) / minmax(0, 1.1fr) minmax(0, 1fr);
    column-gap: var(--space-6);
  }

  .code {
    display: flex;
    grid-area: 1 / 1;
    flex-direction: column;
    align-items: flex-start;
    gap: var(--space-2);
    color: var(--text-strong);
    font-family: var(--font-mono);
    font-size: 21px;
    line-height: 1.6;
    white-space: nowrap;
  }

  .verdict {
    white-space: normal;
  }

  .in {
    margin-left: var(--space-4);
  }

  .stop {
    color: var(--link-3);
  }

  .stop.now {
    border-radius: var(--radius-sm);
    background: var(--surface-raised);
    font-weight: var(--weight-semibold);
  }

  .line {
    min-height: 44px;
    padding: 0 var(--space-3);
    border: 1px solid var(--link-2);
    border-radius: var(--radius-md);
    background: var(--surface-raised);
    color: var(--link-2);
    font: inherit;
    cursor: pointer;
  }

  .line.now {
    background: var(--link-2);
    color: var(--surface-sunken);
  }

  .line[aria-pressed='false'] {
    border: 1px dashed var(--line-strong);
    background: transparent;
    color: var(--text-muted);
    text-decoration: line-through;
  }

  .from {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
    margin-top: var(--space-6);
    color: var(--link-1);
  }

  .from span {
    width: 100%;
    color: var(--text-muted);
    font-family: var(--font-sans);
    font-size: var(--text-small);
  }

  .stack {
    display: flex;
    grid-area: 1 / 2 / span 2;
    flex-direction: column;
    gap: var(--space-2);
    min-width: 0;
    min-height: 0;
  }

  .label {
    color: var(--text-muted);
    font-size: var(--text-small);
  }

  /* Places for the calls and one more under them, where the call without room is shown. */
  ol {
    --indent: 14px;

    display: grid;
    flex: 1;
    grid-template-rows: repeat(7, minmax(0, 78px));
    gap: 6px;
    min-height: 0;
    padding: 0;
    list-style: none;
    font-family: var(--font-mono);
    font-size: 17px;
  }

  li {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
    margin-left: calc(var(--deep) * var(--indent));
    padding: 0 var(--space-4);
    border: 1px solid var(--link-1);
    border-radius: var(--radius-md);
    color: var(--link-1);
    white-space: nowrap;
  }

  li.free {
    border: 1px dashed var(--line-strong);
  }

  .waits {
    color: var(--text-muted);
    font-family: var(--font-sans);
    font-size: var(--text-small);
  }

  li.top {
    background: var(--surface-raised);
    font-weight: var(--weight-semibold);
  }

  li.stopped {
    border-color: var(--link-3);
    color: var(--link-3);
  }

  li.over {
    border: 1px dashed var(--danger);
    color: var(--danger);
  }

  .out {
    grid-area: 2 / 1;
    padding-top: var(--space-8);
  }

  .written {
    min-height: 1.5em;
    color: var(--link-2);
    font-size: 48px;
    line-height: 1.3;
    font-weight: var(--weight-semibold);
    font-variant-numeric: tabular-nums;
    word-spacing: 0.2em;
  }

  .verdict {
    color: var(--text-muted);
    font-size: 17px;
    line-height: 1.5;
  }

  .verdict.bad {
    color: var(--danger);
  }

  @media (max-width: 1099px) {
    .rc-board {
      column-gap: var(--space-3);
    }

    .code {
      gap: 1px;
      font-size: 13px;
    }

    .line {
      min-height: 28px;
      padding: 0 var(--space-2);
    }

    .verdict {
      font-size: var(--text-small);
    }

    .from {
      margin-top: var(--space-1);
    }

    .stack {
      gap: var(--space-1);
    }

    ol {
      --indent: 5px;

      grid-template-rows: repeat(7, minmax(0, 36px));
      gap: 3px;
      font-size: 12px;
    }

    li {
      padding: 0 var(--space-2);
    }

    .out {
      padding-top: var(--space-1);
    }

    .written {
      font-size: 19px;
    }
  }
</style>
