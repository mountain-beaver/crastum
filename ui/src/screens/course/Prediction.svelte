<script lang="ts">
  // The opening: a puzzle and a guess before anything is explained. The guess is a tap here or a
  // movement in the model; then the model shows what happens, and only then come the words.
  import { tick } from 'svelte'
  import { t } from '../../lib/i18n'
  import type { LessonModel, LessonText } from '../../lib/lessons/types'
  import { Button, Icon } from '../../lib/ui'
  import Prose from './Prose.svelte'

  let { model, predict, onnext }: { model: LessonModel; predict: LessonText['predict']; onnext: () => void } = $props()

  let given = $state.raw<{ option: string | null; reply: string; values?: Readonly<Record<string, string>> } | null>(null)
  let answer: HTMLElement | undefined = $state()

  const reply = $derived(given ? predict.replies[given.reply].replace(/\{(\w+)\}/g, (_, name: string) => given?.values?.[name] ?? '') : '')

  async function guess(option: string | null) {
    if (given) return
    given = { option, ...model.guess(option ?? undefined) }
    await tick()
    // The pressed button is gone or done: the reply takes the focus.
    answer?.focus({ preventScroll: true })
    answer?.scrollIntoView({ block: 'nearest' })
  }
</script>

<h2 class="sr-only">{predict.title}</h2>
<Prose text={predict.text} />

{#if predict.options}
  <div class="options" role="group" aria-label={predict.title}>
    {#each Object.entries(predict.options) as [key, label] (key)}
      <button type="button" class:mine={given?.option === key} aria-disabled={given ? 'true' : undefined} data-testid="guess" onclick={() => void guess(key)}>
        {label}
        {#if given?.option === key}<span class="yours">{t('course.predict.yours')}</span>{/if}
      </button>
    {/each}
  </div>
{:else if !given}
  <div class="commit">
    <Button variant="primary" data-testid="guess" onclick={() => void guess(null)}>{predict.commit}</Button>
  </div>
{/if}

{#if given}
  <div class="reply" tabindex="-1" bind:this={answer} data-testid="guess-reply">
    <p>{reply}</p>
    <button type="button" class="on" onclick={onnext}>{t('course.predict.next')}<Icon name="chevron-down" /></button>
  </div>
{/if}

<style>
  .options {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    margin-top: var(--space-6);
  }

  .options button {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: var(--space-3);
    min-height: 48px;
    padding: var(--space-2) var(--space-5);
    border: 0;
    border-radius: var(--radius-lg);
    background: var(--surface-raised);
    color: var(--text-strong);
    font-size: 16px;
    text-align: start;
    cursor: pointer;
    transition:
      background-color var(--dur-fast) var(--ease-out),
      color var(--dur-fast) var(--ease-out);
  }

  .options button[aria-disabled] {
    background: transparent;
    color: var(--text-muted);
    cursor: default;
  }

  .options .mine[aria-disabled] {
    background: var(--pressed);
    color: var(--text-strong);
  }

  .yours {
    color: var(--text);
    font-size: var(--text-small);
  }

  @media (hover: hover) {
    .options button:not([aria-disabled]):hover {
      background: var(--pressed);
    }

    .on:hover {
      background: var(--hover);
    }
  }

  .commit {
    margin-top: var(--space-6);
  }

  .reply {
    margin-top: var(--space-6);
    color: var(--text-strong);
    font-size: 17px;
    line-height: 1.55;
    outline: none;
    animation: appear var(--fade-panel) var(--ease-out);
  }

  .on {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    min-height: var(--hit);
    margin: var(--space-3) 0 0 calc(-1 * var(--space-3));
    padding: 0 var(--space-3);
    border: 0;
    border-radius: var(--radius-md);
    background: transparent;
    color: var(--text-strong);
    font-size: 16px;
    font-weight: var(--weight-medium);
    cursor: pointer;
  }

  @keyframes appear {
    from {
      opacity: 0;
    }
  }

  @media (max-width: 1099px) {
    .reply {
      scroll-margin-bottom: var(--space-4);
      font-size: 16px;
    }
  }
</style>
