<script lang="ts">
  // A built-in lesson (D-122): loads its content when it opens. The heading is there from the
  // first frame; a load that fails says so and can be tried again.
  import { tick } from 'svelte'
  import { inLanguage, t } from '../../lib/i18n'
  import { isLesson, lessonOf } from '../../lib/lessons/registry'
  import type { Lesson } from '../../lib/lessons/types'
  import { router } from '../../lib/router/router.svelte'
  import { Button, Empty, Page, PageHeading } from '../../lib/ui'
  import LessonPage from './LessonPage.svelte'

  // The shell mounts this screen anew for every lesson.
  const id = isLesson(router.tab) ? router.tab : null
  let lesson: Lesson | null = $state.raw(null)
  let failed = $state(false)
  let waiting = $state(false)

  async function load() {
    if (!id) return
    failed = false
    const slow = setTimeout(() => (waiting = true), 400)
    try {
      const loaded = (await lessonOf(id).load()).default
      // The waiting page takes its heading (or Retry) with it: the focus goes to the new heading.
      const held = !!document.activeElement?.closest('[data-waiting]')
      lesson = loaded
      if (held) {
        await tick()
        document.querySelector<HTMLElement>('main h1')?.focus({ preventScroll: true })
      }
    } catch {
      failed = true
    } finally {
      clearTimeout(slow)
      waiting = false
    }
  }

  void load()

  /** The button is gone for the time of the try: a try that fails too gets the focus back. */
  async function again() {
    await load()
    await tick()
    if (failed) document.querySelector<HTMLElement>('[data-waiting] button')?.focus({ preventScroll: true })
  }

  $effect(() => {
    document.title = t('app.pageTitle', { page: id ? inLanguage(lessonOf(id).title) : t('shell.route.course') })
  })
</script>

{#if id && lesson}
  <LessonPage {id} {lesson} />
{:else if id}
  <div class="wait" aria-busy={!failed} data-waiting>
    <PageHeading text={inLanguage(lessonOf(id).title)} />
    {#if failed}
      <div role="alert" data-testid="course-failed">
        <p><strong>{t('course.failed.title')}</strong></p>
        <p>{t('course.failed.line')}</p>
        <Button variant="primary" icon="rotate-ccw" onclick={() => void again()}>{t('action.retry')}</Button>
      </div>
    {:else if waiting}
      <p role="status">{t('course.loading')}</p>
    {/if}
  </div>
{:else}
  <Page title={t('course.missing.title')}>
    <Empty title={t('course.missing.title')} line={t('course.missing.line')} action={{ label: t('course.missing.action'), onclick: () => router.go('start') }} />
  </Page>
{/if}

<style>
  .wait {
    display: flex;
    flex-direction: column;
    gap: var(--space-5);
    max-width: 560px;
    padding: clamp(28px, 9vh, 88px) clamp(var(--page-gutter), 5vw, 72px);
  }

  .wait :global(h1) {
    color: var(--text-strong);
    font-size: clamp(30px, 3.4vw, 44px);
    font-weight: var(--weight-semibold);
    line-height: 1.1;
    letter-spacing: var(--tracking-heading);
  }

  .wait div {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: var(--space-3);
  }

  strong {
    color: var(--text-strong);
  }
</style>
