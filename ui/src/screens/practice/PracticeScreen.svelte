<script lang="ts">
  // Review (owned by the practice agent): today's queue is the screen. Practice by topic and Past
  // results are pages under it, and a check or its recap takes their place. Leaving an exam
  // pauses it: the queue then offers Resume / Discard.
  import { tick } from 'svelte'
  import { t } from '../../lib/i18n'
  import { router } from '../../lib/router/router.svelte'
  import { Button, Dialog, Page } from '../../lib/ui'
  import ExamView from './ExamView.svelte'
  import { kindLabel, practice } from './practice.svelte'
  import RecapView from './RecapView.svelte'
  import ResultsPanel from './ResultsPanel.svelte'
  import ReviewPanel from './ReviewPanel.svelte'
  import TrainingPanel from './TrainingPanel.svelte'

  const attempt = $derived(practice.attempt)
  const recap = $derived(practice.recap)
  const view = $derived(
    practice.view === 'exam' && attempt ? 'exam' : practice.view === 'recap' && recap ? 'recap' : 'overview',
  )
  const sub = $derived(router.tab === 'training' || router.tab === 'results' ? router.tab : 'review')
  const title = $derived(
    view === 'exam' && attempt
      ? kindLabel(attempt.kind)
      : view === 'recap' && recap
        ? kindLabel(recap.kind)
        : sub === 'results'
          ? t('practice.results.title')
          : t('practice.training.title'),
  )
  const subtitle = $derived(
    view === 'exam' && attempt
      ? t('practice.exam.subtitle', { n: Math.min(attempt.status.cursor + 1, attempt.status.total), total: attempt.status.total })
      : view === 'recap'
        ? t('practice.recap.subtitle')
        : undefined,
  )

  // The queue, its pages and a check share one scroller: each starts at its top.
  $effect(() => {
    void view
    void sub
    document.getElementById('main')?.scrollTo(0, 0)
  })

  const heading = () => document.querySelector<HTMLElement>('#main h1[data-page-heading]')

  async function open(tab: 'review' | 'training' | 'results') {
    router.setTab(tab)
    await tick()
    heading()?.focus({ preventScroll: true })
  }

  /** Back to the queue: focus returns to the link that led away from it. */
  async function back() {
    const from = sub
    router.setTab('review')
    await tick()
    ;(document.querySelector<HTMLElement>(`[data-testid=other-${from}]`) ?? heading())?.focus()
  }

  /** The page a check was started from: Exit returns there (the store opens training). */
  let home: 'review' | 'training' = 'review'
  $effect(() => {
    if (view === 'overview') home = sub === 'training' ? 'training' : 'review'
  })

  function exit() {
    practice.exit()
    router.setTab(home)
  }

  let confirmDiscard = $state(false)
  let confirmReplace = $state(false)
  /** Set when the learner confirms: the new attempt starts once the dialog is gone (focus). */
  let replaceAccepted = false

  // Dialog state follows the store (a start waiting for a decision).
  $effect(() => {
    confirmReplace = practice.pending !== null
  })

  // The control that was used is gone (the recap's "All results", a discarded attempt): the
  // heading of the page takes the focus (E8).
  $effect(() => {
    const target = practice.focusTarget
    if (view !== 'overview' || !(target === 'tab' || (target === 'heading' && !practice.attempt))) return
    practice.focusTarget = null
    void tick().then(() => heading()?.focus({ preventScroll: true }))
  })

  // Leaving the screen (any route change) pauses an exam in progress.
  $effect(() => {
    return () => {
      practice.view = 'overview'
    }
  })
</script>

{#if view === 'overview' && sub === 'review'}
  <ReviewPanel onopen={(tab) => void open(tab)} ondiscard={() => (confirmDiscard = true)} />
{:else}
  <div class="sub">
    <Page {title} {subtitle}>
      {#snippet actions()}
        {#if view === 'exam'}
          <Button icon="arrow-left" onclick={exit}>{t('practice.exam.exit')}</Button>
        {:else if view === 'recap'}
          <Button icon="arrow-left" onclick={() => practice.closeRecap()}>{t('practice.recap.all')}</Button>
        {:else}
          <Button icon="arrow-left" data-testid="back-to-queue" onclick={() => void back()}>{t('practice.back')}</Button>
        {/if}
      {/snippet}
      {#if view === 'exam'}
        <ExamView />
      {:else if view === 'recap'}
        <RecapView />
      {:else if sub === 'results'}
        <ResultsPanel />
      {:else}
        <TrainingPanel ondiscard={() => (confirmDiscard = true)} onqueue={() => void open('review')} />
      {/if}
    </Page>
  </div>
{/if}

<!-- Always mounted, so screen readers announce the whole result when the text changes (E8). -->
<div class="sr-only" role="status" aria-live="polite" aria-atomic="true" data-testid="practice-live">
  {practice.announcement}
</div>

<Dialog
  bind:open={confirmDiscard}
  title={t('practice.discard.title')}
  description={t('practice.discard.body')}
  onclose={() => {
    // The paused row is gone: focus goes to the page heading once the dialog has released the page.
    if (!practice.attempt) practice.focusTarget = 'heading'
  }}
>
  {#snippet footer()}
    <Button data-initial-focus onclick={() => (confirmDiscard = false)}>{t('action.keepWorking')}</Button>
    <Button
      variant="primary"
      onclick={() => {
        confirmDiscard = false
        practice.discard()
      }}>{t('practice.discard.confirm')}</Button
    >
  {/snippet}
</Dialog>

<Dialog
  bind:open={confirmReplace}
  title={t('practice.replace.title')}
  description={t('practice.replace.body')}
  onclose={() => {
    if (replaceAccepted) practice.confirmPending()
    else practice.cancelPending()
    replaceAccepted = false
  }}
>
  {#snippet footer()}
    <!-- The last decision before the dialog closes counts; once it closes the panel is inert. -->
    <Button
      data-initial-focus
      onclick={() => {
        replaceAccepted = false
        confirmReplace = false
      }}>{t('action.keepWorking')}</Button
    >
    <Button
      variant="primary"
      onclick={() => {
        replaceAccepted = true
        confirmReplace = false
      }}>{t('practice.replace.confirm')}</Button
    >
  {/snippet}
</Dialog>

<style>
  /* Pages under the queue keep its column. */
  .sub {
    --page-max: var(--start-max);
  }
</style>
