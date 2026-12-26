<script lang="ts">
  // The program of a task, and its traceback. The text came from a model: every piece is a text
  // node, never HTML. Line numbers are the window's own, so selecting does not pick them up.
  import { tokenizePython, type CodeTask } from '../../lib/data/task-code'
  import { t } from '../../lib/i18n'
  import { Button } from '../../lib/ui'

  let { task }: { task: CodeTask } = $props()

  const source = $derived(task.blocks.flatMap((b) => (b.type === 'code' ? [b.lines.join('\n')] : [])).join('\n\n'))
  let copied: 'yes' | 'failed' | null = $state(null)

  async function copy() {
    try {
      await navigator.clipboard.writeText(source)
      copied = 'yes'
    } catch {
      copied = 'failed'
    }
  }

  $effect(() => {
    void source
    copied = null
  })
</script>

<figure class="win" data-testid="code-window" aria-label={t('lesson.code.label')}>
  <figcaption class="head">
    <span class="file">{task.file ?? 'Python'}</span>
    {#if source}
      <Button variant="quiet" size="sm" data-testid="code-copy" onclick={() => void copy()}>
        {copied === 'yes' ? t('lesson.actions.copied') : t('lesson.actions.copy')}
      </Button>
    {/if}
  </figcaption>
  <span class="sr-only" role="status">{copied === 'yes' ? t('lesson.actions.copied') : ''}</span>
  {#if copied === 'failed'}
    <p class="failed" role="alert">{t('lesson.rich.copyFailed')}</p>
  {/if}
  {#each task.blocks as block, b (b)}
    {#if block.type === 'code'}
      <!-- A long line scrolls inside the window; the keyboard must be able to scroll it. -->
      <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
      <div class="scroll" role="region" tabindex="0" aria-label={t('lesson.code.label')}>
        <ol class="lines" data-testid="code-lines">
          {#each tokenizePython(block.lines.join('\n')) as row, i (i)}
            <li><code>{#each row as [kind, text], k (k)}<span class={kind}>{text}</span>{/each}</code></li>
          {/each}
        </ol>
      </div>
    {:else}
      <div class="trace">
        <p class="title">{t('lesson.code.traceback')}</p>
        <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
        <div class="scroll" role="region" tabindex="0" aria-label={t('lesson.code.traceback')}>
          <pre data-testid="code-trace">{block.lines.slice(0, -1).join('\n')}</pre>
        </div>
        <p class="last">{block.lines.at(-1)}</p>
      </div>
    {/if}
  {/each}
</figure>

<style>
  .win {
    min-width: 0;
    margin: 0;
    overflow: hidden;
    border: var(--border) solid var(--line);
    border-radius: var(--radius-lg);
    background: var(--surface);
    text-align: left;
  }

  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
    padding: var(--space-1) var(--space-2) var(--space-1) var(--space-4);
    border-bottom: var(--border) solid var(--line);
  }

  .file {
    min-width: 0;
    overflow: hidden;
    color: var(--text-muted);
    font-family: var(--font-mono);
    font-size: var(--text-meta);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  @media (pointer: coarse) {
    .head :global(.btn) {
      min-height: var(--hit);
    }
  }

  .scroll {
    overflow-x: auto;
  }

  .scroll:focus-visible {
    outline-offset: -2px;
  }

  ol,
  pre,
  .last,
  code {
    font-family: var(--font-mono);
    font-variant-ligatures: none;
  }

  ol {
    width: max-content;
    min-width: 100%;
    margin: 0;
    padding: var(--space-2) 0;
    list-style: none;
    counter-reset: line;
    font-size: 0.8125rem;
    line-height: 1.75;
  }

  li {
    display: flex;
    gap: var(--space-3);
    padding-right: var(--space-4);
    counter-increment: line;
  }

  li::before {
    content: counter(line);
    flex: none;
    width: 4ch;
    color: var(--text-muted);
    text-align: right;
    user-select: none;
  }

  code {
    color: var(--text);
    white-space: pre;
    tab-size: 4;
  }

  .kw {
    color: var(--accent-text);
  }

  .lit {
    color: var(--aqua);
  }

  .com {
    color: var(--text-muted);
    font-style: italic;
  }

  .def {
    color: var(--text-strong);
    font-weight: 700;
  }

  .trace {
    border-top: var(--border) solid var(--line);
  }

  .title {
    padding: var(--space-2) var(--space-4) 0;
    color: var(--text-muted);
    font-size: var(--text-meta);
    font-weight: var(--weight-medium);
  }

  pre,
  .last {
    margin: 0;
    padding: var(--space-1) var(--space-4) 0;
    font-size: var(--text-meta);
    line-height: 1.7;
  }

  pre {
    width: max-content;
    min-width: 100%;
    color: var(--text-muted);
  }

  .last {
    padding-block: 0 var(--space-3);
    color: var(--text-strong);
    overflow-wrap: anywhere;
    white-space: pre-wrap;
  }

  .failed {
    padding: var(--space-2) var(--space-4) 0;
    color: var(--danger);
    font-size: var(--text-meta);
  }
</style>
