<script lang="ts">
  // The core sample under the sine model: loading, the value, or why there is none.
  import { tick, untrack } from 'svelte'
  import { t } from '../../lib/i18n'
  import { Button, Icon } from '../../lib/ui'
  import { SAMPLE_ANGLE, type CoreSample } from './core-sample.svelte'

  interface Props {
    sample: CoreSample
    /** The angle on the wheel, in degrees. */
    angle: number
  }

  let { sample, angle }: Props = $props()
  $effect(() => {
    const next = angle
    untrack(() => {
      if (next !== sample.angle) void sample.compute(next)
    })
  })
  const s = $derived(sample.state)
  /** The angle the text is about: of the value shown, else of the wheel. */
  const at = $derived(s.kind === 'ready' ? s.angle : angle)
  let retry: HTMLButtonElement | undefined = $state()

  async function again() {
    await sample.compute()
    // Keep focus on the action that re-rendered (E8).
    await tick()
    retry?.focus()
  }
</script>

<div class="core" class:failed={s.kind === 'error'} data-testid="sample-status" data-state={s.kind} aria-busy={s.kind === 'loading'}>
  <!-- One mounted live region announces loading and the value in full (E8). -->
  <!-- Once the wheel is turned the slider speaks the value: this line stays quiet. -->
  <div class="line" role="status" aria-live={angle === SAMPLE_ANGLE ? 'polite' : 'off'}>
    <Icon name={s.kind === 'error' ? 'circle-alert' : 'circle-check'} />
    <span class="name">{t('lesson.sample.core')}</span>
    <span data-testid="sample-angle" data-angle={at}>{t('lesson.sample.expr', { angle: at })}</span>
    {#if s.kind === 'loading'}
      <span>{t('lesson.sample.loading')}</span>
    {:else if s.kind === 'ready'}
      <span class="value" data-testid="sample-value" data-source={s.source}>{s.value}</span>
      <span class="sr-only">{t(`lesson.sample.via.${s.source}`)}</span>
    {/if}
  </div>
  {#if s.kind === 'error'}
    <div class="error" role="alert">
      <p class="error-title">{t(`error.${s.code}.title`)}</p>
      <p>{t(`error.${s.code}.body`)}</p>
    </div>
    <Button size="sm" bind:element={retry} onclick={() => void again()}>{t('action.retry')}</Button>
  {/if}
</div>

<style>
  .core {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2) var(--space-3);
    min-width: 0;
  }

  .line {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    color: var(--text-muted);
    font-size: var(--text-meta);
    white-space: nowrap;
  }

  .line :global(.icon) {
    width: var(--icon-sm);
    height: var(--icon-sm);
    color: var(--success);
  }

  .failed .line :global(.icon) {
    color: var(--danger);
  }

  .name {
    font-weight: var(--weight-medium);
  }

  .value {
    color: var(--text);
    font-family: var(--font-mono);
    font-variant-numeric: tabular-nums;
  }

  .failed {
    flex-basis: 100%;
    order: 3;
    padding: var(--space-2) 0 var(--space-3);
  }

  .error {
    flex-basis: 100%;
    padding-left: var(--space-3);
    font-size: var(--text-small);
  }

  .error-title {
    color: var(--danger);
    font-weight: var(--weight-semibold);
  }
</style>
