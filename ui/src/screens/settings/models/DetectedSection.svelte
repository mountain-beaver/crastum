<script module lang="ts">
  import { tutor } from '../../../lib/data/tutor.svelte'
  import { DetectedCards } from './detected.svelte'

  const reread = async () => {
    await tutor.refreshConfig()
    return tutor.config
  }

  // One per window: a connection that is still being tested is shown again on the way back.
  const cards = new DetectedCards({
    port: () => tutor.port,
    refresh: reread,
    config: reread,
    tested: (id, code) => tutor.noteTest(id, code),
    setActive: (id) => tutor.setActive(id),
  })
</script>

<script lang="ts">
  // Programs and Ollama found on this computer: looked for once on each visit and on Refresh.
  import { onMount } from 'svelte'
  import { t } from '../../../lib/i18n'
  import { Button, toast } from '../../../lib/ui'
  import { kindName } from '../../../lib/data/tutor-text'
  import DetectedCard from './DetectedCard.svelte'
  import { cardsOf, type Card } from './detected.svelte'

  const uid = $props.id()
  const config = $derived(tutor.config)
  const list = $derived(
    cardsOf({
      detected: cards.detected,
      looking: cards.looking,
      providers: config?.providers ?? [],
      activeId: tutor.active?.id ?? null,
      signedOut: (p) => tutor.statusOf(p) === 'signIn',
      ollamaDefault: config?.kinds.find((k) => k.kind === 'ollama')?.default_endpoint ?? '',
    }),
  )

  onMount(() => {
    void tutor.start().then(() => cards.detect())
  })

  async function announce(card: Card, action: Promise<boolean>) {
    if (await action) toast.show(t('settings.add.connected', { name: card.profile?.label ?? kindName(card.kind) }))
  }
</script>

<section class="m-section" aria-labelledby="{uid}-h" data-setting="detected">
  <div class="m-head">
    <h2 class="m-title" id="{uid}-h">{t('settings.detected.title')}</h2>
    <Button
      variant="ghost"
      size="sm"
      icon="refresh-cw"
      data-testid="detected-refresh"
      aria-busy={cards.looking}
      aria-disabled={cards.looking}
      onclick={() => void cards.detect()}>{t('settings.detected.refresh')}</Button
    >
  </div>
  <p class="sr-only" role="status">{cards.looking ? t('settings.detected.looking') : ''}</p>
  {#if cards.failed}<p class="m-bad failed" role="alert">{t('settings.detected.failed')}</p>{/if}
  <ul class="m-list group-box">
    {#each list as card (card.kind)}
      <DetectedCard
        {card}
        busy={cards.busy(card.kind)}
        problem={cards.problem(card.kind)}
        command={config?.kinds.find((k) => k.kind === card.kind)?.sign_in ?? ''}
        model={cards.model(card)}
        onmodel={(m) => (cards.choice = m)}
        onconnect={() => announce(card, cards.connect(card))}
        onuse={async () => void (await cards.use(card))}
        onrecheck={() => announce(card, cards.recheck(card))}
      />
    {/each}
  </ul>
</section>

<style>
  .failed {
    margin-bottom: var(--space-3);
  }
</style>
