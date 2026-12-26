<script lang="ts">
  // One lesson. The live model holds one side of the page and stays in view; the text beside it
  // drives it: the part being read puts the model into its state. On a phone the model is on top.
  import { onDestroy, onMount, tick } from 'svelte'
  import { inLanguage, locale, t } from '../../lib/i18n'
  import { numbersOf } from '../../lib/lessons/kit/format'
  import { lessonOf, type LessonId } from '../../lib/lessons/registry'
  import { START, type Lesson } from '../../lib/lessons/types'
  import { PageHeading } from '../../lib/ui'
  import { useHeaderActions } from '../../shell/header-actions.svelte'
  import Ending from './Ending.svelte'
  import Prediction from './Prediction.svelte'
  import Prose from './Prose.svelte'
  import { watchParts } from './spy'
  import TaskCard from './TaskCard.svelte'
  import { CourseTasks } from './tasks.svelte'

  let { id, lesson }: { id: LessonId; lesson: Lesson } = $props()

  // Fixed for the life of the page: the shell mounts it anew for every lesson.
  // svelte-ignore state_referenced_locally
  numbersOf(lesson.text)
  // svelte-ignore state_referenced_locally
  const model = lesson.createModel()
  // svelte-ignore state_referenced_locally
  const tasks = new CourseTasks(id, lesson.sections.flatMap((s) => s.tasks))
  const View = $derived(lesson.view)
  const text = $derived(inLanguage(lesson.text))
  const total = tasks.list.length

  let part = $state(START)
  /** Goals reached so far; the model forgets them when it moves on. */
  let reached: Readonly<Record<string, boolean>> = $state.raw({})
  let page: HTMLElement | undefined = $state()

  $effect(() => {
    if (model.done && !reached[part]) reached = { ...reached, [part]: true }
  })

  // The texts of open sessions follow the language too.
  let spoken = locale.current
  $effect(() => {
    if (locale.current === spoken) return
    spoken = locale.current
    void tasks.restore()
  })

  function read(next: string) {
    if (next === part) return
    part = next
    model.show(next)
  }

  onMount(() => {
    // Where the model lies over the text; the same two conditions as in the styles.
    const narrow = window.matchMedia('(max-width: 1099px) and (min-height: 481px), (max-width: 599px)')
    let unwatch = watchParts(page!, narrow.matches, read)
    const change = () => {
      unwatch()
      unwatch = watchParts(page!, narrow.matches, read)
    }
    narrow.addEventListener('change', change)
    return () => {
      narrow.removeEventListener('change', change)
      unwatch()
    }
  })
  onDestroy(() => model.stop())

  async function goTo(selector: string) {
    await tick()
    const el = page?.querySelector<HTMLElement>(selector)
    el?.focus({ preventScroll: true })
    el?.scrollIntoView({ block: 'start' })
  }

  // The model comes before the text in the order of Tab. From the goal of a section one key leads
  // to it, and Escape leads back to the same place in the text.
  let stage: HTMLElement | undefined = $state()
  let cameFrom: HTMLElement | null = null

  function toModel(e: MouseEvent & { currentTarget: HTMLElement }) {
    cameFrom = e.currentTarget
    stage?.querySelector<HTMLElement>('[role="slider"]:not([aria-disabled="true"]), input, button')?.focus({ preventScroll: true })
  }

  function backToText(e: KeyboardEvent) {
    if (e.key !== 'Escape' || !cameFrom?.isConnected) return
    e.preventDefault()
    e.stopPropagation()
    cameFrom.focus({ preventScroll: true })
  }

  useHeaderActions(progress)
</script>

{#snippet progress()}
  <span class="done" role="img" aria-label={t('course.progress', { done: tasks.finished, total })} data-testid="course-progress">
    {#each tasks.list as task (task.id)}<i class:full={task.finished}></i>{/each}
  </span>
{/snippet}

<article class="course" bind:this={page} data-testid="course" data-part-now={part}>
  <header>
    <PageHeading text={inLanguage(lessonOf(id).title)} />
    <p>{text.lead}</p>
  </header>

  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <section class="stage" aria-label={t('course.model')} data-testid="stage" bind:this={stage} onkeydown={backToText}>
    <View {model} words={text.words} />
  </section>

  <div class="reading">
    <section class="part first" data-part={START}>
      <Prediction {model} predict={text.predict} onnext={() => void goTo(`#part-${lesson.sections[0].id}`)} />
    </section>

    {#each lesson.sections as section (section.id)}
      {@const words = text.sections[section.id]}
      <section class="part" data-part={section.id} aria-labelledby="part-{section.id}">
        <h2 id="part-{section.id}" tabindex="-1">{words.title}</h2>
        <Prose text={words.text} />
        <!-- Both lines take the same room, so nothing moves when the goal is reached. -->
        <div class="goal" class:reached={reached[section.id]} data-testid="goal">
          <span class="mark" aria-hidden="true"></span>
          <p class="ask" aria-hidden={reached[section.id]}>{words.goal.ask}</p>
          <p class="well" aria-hidden={!reached[section.id]}>{words.goal.done}</p>
          <span class="sr-only" role="status">{reached[section.id] ? `${t('course.goal.done')}. ${words.goal.done}` : ''}</span>
          <button type="button" class="go" data-testid="to-model" onclick={toModel}>{t('course.goal.go')}</button>
        </div>
        {#each section.tasks as taskId (taskId)}
          <TaskCard task={tasks.byId(taskId)} n={tasks.list.findIndex((x) => x.id === taskId) + 1} {total} />
        {/each}
      </section>
    {/each}

    <Ending {id} {text} {tasks} next={lessonOf(id).next} onopen={(task) => void goTo(`#task-${task}`)} />
  </div>
</article>

<style>
  .course {
    /* Holds the visually hidden texts: without it they would make the whole window scroll. */
    position: relative;
    display: grid;
    grid-template: auto 1fr / minmax(400px, 0.78fr) minmax(0, 1fr);
    min-height: 100%;
  }

  header,
  .reading {
    grid-column: 1;
    width: 100%;
    max-width: 600px;
    padding-inline: clamp(32px, 3.6vw, 64px);
    justify-self: end;
  }

  header {
    padding-top: clamp(28px, 9vh, 88px);
  }

  header :global(h1) {
    color: var(--text-strong);
    font-size: clamp(30px, 3.4vw, 44px);
    font-weight: var(--weight-semibold);
    line-height: 1.1;
    letter-spacing: var(--tracking-heading);
    text-wrap: balance;
  }

  header p {
    margin-top: var(--space-3);
    color: var(--text-muted);
    font-size: 17px;
    line-height: 1.45;
  }

  .stage {
    position: sticky;
    top: 0;
    z-index: 1;
    display: flex;
    flex-direction: column;
    grid-area: 1 / 2 / span 2;
    height: calc(100dvh - var(--header-h));
    background: var(--surface-sunken);
  }

  .part {
    padding-block: 0 clamp(72px, 14vh, 140px);
  }

  .part.first {
    min-height: 62vh;
    padding-top: clamp(24px, 5vh, 44px);
  }

  h2 {
    margin-bottom: var(--space-4);
    padding-top: var(--space-6);
    color: var(--text-strong);
    font-size: 24px;
    font-weight: var(--weight-semibold);
    line-height: 1.2;
    letter-spacing: var(--tracking-h2);
    outline-offset: 4px;
    text-wrap: balance;
  }

  .goal {
    position: relative;
    display: grid;
    grid-template-columns: 18px 1fr;
    gap: 0 var(--space-3);
    margin-block: var(--space-6) var(--space-8);
    font-size: 16px;
    line-height: 1.55;
  }

  .goal p {
    grid-area: 1 / 2;
    transition: opacity var(--fade-panel) var(--ease-out);
  }

  .ask {
    color: var(--text-strong);
    font-weight: var(--weight-medium);
  }

  .well {
    opacity: 0;
  }

  .reached .ask {
    opacity: 0;
  }

  .reached .well {
    opacity: 1;
  }

  /* An open ring to fill: it closes when the model reports the goal. */
  .mark {
    width: 14px;
    height: 14px;
    margin-top: 5px;
    border: 2px solid var(--text-muted);
    border-radius: 50%;
    transition:
      background-color var(--dur-base) var(--ease-out),
      border-color var(--dur-base) var(--ease-out);
  }

  .reached .mark {
    border-color: var(--success);
    background: var(--success);
  }

  /* Only for the keyboard: seen while it has the focus. */
  .go {
    position: absolute;
    top: 100%;
    left: 0;
    z-index: 1;
    margin-top: var(--space-1);
    padding: var(--space-2) var(--space-3);
    border: 0;
    border-radius: var(--radius-md);
    background: var(--surface-raised);
    color: var(--text-strong);
    font-size: var(--text-small);
    font-weight: var(--weight-medium);
    pointer-events: none;
  }

  .go:not(:focus) {
    opacity: 0;
  }

  .done {
    display: inline-flex;
    gap: 4px;
    margin-inline: var(--space-3);
  }

  .done i {
    width: 16px;
    height: 4px;
    border-radius: var(--radius-pill);
    background: var(--line-strong);
    transition: background-color var(--dur-base) var(--ease-out);
  }

  .done i.full {
    background: var(--success);
  }

  @media (max-width: 1099px) {
    .course {
      --stage-h: clamp(250px, 44dvh, 400px);
      display: block;
    }

    header,
    .reading {
      max-width: 640px;
      margin-inline: auto;
      padding-inline: var(--page-gutter);
    }

    header {
      padding-block: var(--space-4) var(--space-4);
    }

    header p {
      margin-top: var(--space-1);
      font-size: var(--text-lead);
    }

    .stage {
      height: var(--stage-h);
    }

    .part {
      padding-bottom: var(--space-12);
    }

    .part.first {
      min-height: 0;
      padding-top: var(--space-5);
    }

    h2,
    .part :global([id^='task-']) {
      scroll-margin-top: calc(var(--stage-h) + var(--space-2));
    }

    /* Shown together with the goal above it. */
    .go {
      scroll-margin-top: calc(var(--stage-h) + 88px);
    }
  }

  /* A low window: a phone on its side, or a page enlarged twice. Beside the text again. */
  @media (max-width: 1099px) and (max-height: 480px) and (min-width: 600px) {
    .course {
      --stage-h: calc(100dvh - var(--header-h));
      display: grid;
      grid-template: auto 1fr / minmax(0, 1fr) minmax(0, 1fr);
    }

    header :global(h1) {
      font-size: 26px;
    }

    h2,
    .part :global([id^='task-']) {
      scroll-margin-top: var(--space-2);
    }

    .go {
      scroll-margin-top: 88px;
    }
  }

  @media (max-width: 599px) and (max-height: 480px) {
    .course {
      --stage-h: 220px;
    }
  }

  /* The name of the lesson needs the room of the header more than the marks do. */
  @media (max-width: 599px) {
    .done {
      gap: 3px;
      margin-inline: var(--space-1);
    }

    .done i {
      width: 7px;
    }
  }
</style>
