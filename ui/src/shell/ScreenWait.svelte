<script lang="ts">
  // In place of a screen whose file is not here yet, or could not be read. No heading while it is
  // on its way: the focus goes to the heading of the screen itself, as for one already here.
  import { onMount, tick } from 'svelte'
  import { data } from '../lib/data/app.svelte'
  import { t } from '../lib/i18n'
  import type { Area } from '../lib/router/routes'
  import { Button, PageHeading } from '../lib/ui'
  import { screens } from './screens'

  let { area }: { area: Area } = $props()
  let slow = $state(false)

  onMount(() => {
    const timer = setTimeout(() => (slow = true), 400)
    return () => clearTimeout(timer)
  })

  const page = {
    canReload: async () => !data.sessionOnly && (await fetch('./', { method: 'HEAD', cache: 'no-store' }).then((r) => r.ok, () => false)),
    reload: () => location.reload(),
  }

  async function again() {
    await screens.retry(area, page)
    await tick()
    // The button left with this view: the new heading takes its focus.
    if (screens.of(area)) document.querySelector<HTMLElement>('#main h1')?.focus({ preventScroll: true })
  }
</script>

<div class="wait">
  {#if screens.failed(area)}
    <PageHeading text={t('shell.part.failed.title')} />
    <div role="alert" data-testid="screen-failed">
      <p>{t('shell.part.failed.line')}</p>
      <Button variant="primary" icon="rotate-ccw" onclick={() => void again()}>{t('action.retry')}</Button>
    </div>
  {:else if slow}
    <p role="status">{t('shell.part.loading')}</p>
  {/if}
</div>

<style>
  .wait {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    max-width: 560px;
    margin: 0 auto;
    padding: var(--space-12) var(--space-5);
    overflow-wrap: anywhere;
  }

  .wait div {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: var(--space-3);
  }

  p {
    color: var(--text);
    font-size: var(--text-body);
    line-height: var(--leading-body);
  }
</style>
