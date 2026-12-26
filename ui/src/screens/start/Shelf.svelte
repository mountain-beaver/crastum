<script lang="ts">
  // The one list of Start (D-127) with its stage: the learner's own rows, then the ready topics
  // and lessons of the chosen subject.
  import type { Subject } from '../../lib/bridge/places'
  import type { TopicId } from '../../lib/demo'
  import { t } from '../../lib/i18n'
  import { router } from '../../lib/router/router.svelte'
  import { Icon } from '../../lib/ui'
  import { glide } from '../../lib/ui/glide'
  import { PLACE_ICON } from '../../shell/place-icons'
  import { readyGroups, type OwnRow, type Picture, type ReadyRow } from './rows'
  import Stage from './Stage.svelte'
  import SubjectWords from './SubjectWords.svelte'

  interface Props {
    own: readonly OwnRow[]
    /** The topic the plan gives next, always listed in its subject. */
    next?: string
    onopen: (topic: TopicId) => void
  }

  let { own, next, onopen }: Props = $props()

  const groups = $derived(readyGroups(next))
  let chosen = $state<Subject>('mathematics')
  const group = $derived(groups.find((g) => g.place === chosen) ?? groups[0])
  /** Rows slide in after a choice, not when the screen opens (the shell moves the whole screen then). */
  let switched = $state(false)

  /** The picture of the last row that had one under the pointer or focus. */
  let pointed = $state.raw<Picture>()
  const picture = $derived(pointed ?? [...own, ...group.rows].find((row) => row.picture)?.picture ?? undefined)

  function show(row: { picture: Picture | null }) {
    if (row.picture) pointed = row.picture
  }

  function choose(place: Subject) {
    if (place === chosen) return
    chosen = place
    switched = true
    pointed = groups.find((g) => g.place === place)?.rows[0]?.picture
  }

  function open(row: ReadyRow) {
    if (row.kind === 'topic') onopen(row.id)
    else router.go(row.kind === 'lesson' ? 'course' : 'lab', row.id)
  }

  const TESTIDS = { topic: 'start-topic', solids: 'start-solids', lesson: 'start-lesson' } as const
</script>

<div class="shelf">
  <div class="list">
    {#if own.length}
      <div class="glide-list" {@attach glide}>
        {#each own as row (row.kind)}
          <button type="button" class="row" data-glide data-place={row.place} data-testid="start-{row.kind}"
            onpointerenter={() => show(row)} onfocus={() => show(row)} onclick={row.open}>
            <Icon name={row.icon} />
            <span class="text">
              <strong>{row.title}</strong>
              <small>
                {#if row.subjects}
                  <span class="subjects">
                    {#each row.subjects.slice(0, 3) as subject (subject)}
                      <span data-place={subject} title={t(`shell.place.${subject}`)}><Icon name={PLACE_ICON[subject]} /></span>
                    {/each}
                  </span>
                  <span class="sr-only">{row.subjects.map((s) => t(`shell.place.${s}`)).join(', ')}</span>
                {/if}
                {row.detail}{#if row.when}{' · '}<time datetime={row.when.datetime}>{row.when.text}</time>{/if}
              </small>
            </span>
            <span class="chev"><Icon name="chevron-right" /></span>
          </button>
        {/each}
      </div>
    {/if}

    <div class="ready">
      <SubjectWords subjects={groups} chosen={group.place} onchoose={choose} />
      {#key group.place}
        <div class="glide-list rows" class:switched data-testid="start-rows" {@attach glide}>
          {#each group.rows as row (row.id)}
            <button type="button" class="row" data-glide data-place={row.picture.place} data-testid={TESTIDS[row.kind]}
              data-topic={row.kind === 'lesson' ? undefined : row.id} data-lesson={row.kind === 'lesson' ? row.id : undefined}
              onpointerenter={() => show(row)} onfocus={() => show(row)} onclick={() => open(row)}>
              <Icon name={group.icon} />
              <span class="text">
                <strong>
                  {row.title}
                  {#if row.solved}<small class="solved"><Icon name="check" />{t('lesson.start.solved')}</small>{/if}
                </strong>
                <small>{row.about}</small>
              </span>
              <span class="chev"><Icon name="chevron-right" /></span>
            </button>
          {/each}
        </div>
      {/key}
      <button type="button" class="all" data-testid="start-models" onclick={() => router.go('lab', 'sine')}>
        {t('lesson.start.models')}<Icon name="chevron-right" />
      </button>
    </div>
  </div>
  <div class="side">
    <Stage {picture} />
  </div>
</div>

<style>
  .shelf {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1.05fr);
    gap: var(--space-12);
    align-items: start;
  }

  .list {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
  }

  .side {
    position: sticky;
    top: var(--space-6);
    align-self: start;
  }

  /* The room of five rows, so a subject with fewer does not make the page jump. */
  .ready {
    display: flex;
    flex-direction: column;
    align-items: stretch;
    gap: var(--space-2);
    min-height: calc(5 * 64px + 96px);
  }

  /* A row is as wide as its highlight, so the focus ring goes round all of it and the words stay
     on the left edge of the page. */
  .glide-list {
    margin-inline: calc(-1 * var(--space-4));
  }

  .glide-list > :global(.glide) {
    inset-inline: 0;
  }

  .row {
    display: grid;
    grid-template-columns: 18px minmax(0, 1fr) 16px;
    align-items: center;
    gap: 14px;
    width: 100%;
    min-height: 64px;
    padding: var(--space-2) var(--space-4);
    border: 0;
    border-radius: var(--radius-lg);
    background: transparent;
    color: var(--text-strong);
    text-align: left;
    overflow-wrap: anywhere;
    cursor: pointer;
  }

  .row > :global(.icon) {
    width: 18px;
    height: 18px;
    color: var(--subject);
  }

  .text {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  strong {
    font-size: var(--text-lead);
    font-weight: var(--weight-medium);
    line-height: 1.35;
  }

  small {
    color: var(--text-muted);
    font-size: 13px;
    line-height: 1.45;
  }

  .solved {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1);
    margin-left: var(--space-2);
    color: var(--success);
    font-weight: var(--weight-regular);
    white-space: nowrap;
  }

  .solved :global(.icon) {
    width: var(--icon-sm);
    height: var(--icon-sm);
  }

  .subjects {
    display: inline-flex;
    gap: var(--space-1);
    margin-right: var(--space-1);
    vertical-align: -2px;
  }

  .subjects :global(.icon) {
    width: 13px;
    height: 13px;
    color: var(--subject);
  }

  .chev {
    display: grid;
    color: var(--text-muted);
    opacity: 0;
    transform: translateX(-6px);
    transition:
      opacity var(--fade-fast) var(--ease-out),
      transform var(--dur-base) var(--ease-spring);
  }

  /* A rule of another screen colours every icon by its subject; these two follow their text. */
  .chev > :global(.icon),
  .solved > :global(.icon) {
    color: inherit;
  }

  .row:focus-visible {
    outline-offset: -2px;
  }

  .row:focus-visible .chev {
    opacity: 1;
    transform: none;
  }

  .all {
    display: inline-flex;
    align-self: flex-start;
    align-items: center;
    gap: var(--space-1);
    min-height: max(36px, var(--hit));
    /* Under the text of the rows, past the icon column. */
    margin-left: 32px;
    padding: 0;
    border: 0;
    border-radius: var(--radius-md);
    background: transparent;
    color: var(--text-muted);
    font-size: var(--text-small);
    cursor: pointer;
    transition: color var(--dur-fast) var(--ease-out);
  }

  .rows.switched > .row {
    animation: row-in var(--dur-panel) var(--ease-spring) backwards;
  }

  /* The highlight is the first child of a list, so the first row is the second. */
  .rows.switched > .row:nth-of-type(2) { animation-delay: calc(var(--dur-fast) / 5); }
  .rows.switched > .row:nth-of-type(3) { animation-delay: calc(var(--dur-fast) / 5 * 2); }
  .rows.switched > .row:nth-of-type(4) { animation-delay: calc(var(--dur-fast) / 5 * 3); }
  .rows.switched > .row:nth-of-type(5) { animation-delay: calc(var(--dur-fast) / 5 * 4); }

  @keyframes row-in {
    from {
      opacity: 0;
      transform: translateY(10px);
    }
  }

  @keyframes row-fade {
    from {
      opacity: 0;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .rows.switched > .row {
      animation: row-fade var(--fade-base) var(--ease-out) backwards;
    }

    .chev {
      transform: none;
    }
  }

  @media (hover: hover) {
    .row:hover .chev {
      opacity: 1;
      transform: none;
    }

    .all:hover {
      color: var(--text-strong);
    }
  }

  /* Landscape phones: the stage fits the short screen. */
  @media (max-height: 480px) {
    .side > :global(.stage) {
      max-height: 42vh;
    }
  }

  /* One column: the stage stands above the list and takes a third of the screen at most. */
  @container start (max-width: 640px) {
    .shelf {
      grid-template-columns: minmax(0, 1fr);
      gap: var(--space-4);
    }

    .side {
      position: static;
      order: -1;
    }

    .side > :global(.stage) {
      max-height: 33vh;
    }
  }
</style>
