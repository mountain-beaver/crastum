<script lang="ts">
  // The subjects as a quiet line of words: the chosen one strong, the mark under it travels.
  import type { Subject } from '../../lib/bridge/places'
  import { t } from '../../lib/i18n'

  interface Props {
    subjects: readonly { place: Subject; name: string }[]
    chosen: Subject
    onchoose: (place: Subject) => void
  }

  let { subjects, chosen, onchoose }: Props = $props()

  let line: HTMLElement
  let mark: HTMLElement
  let placed = false

  function place() {
    const word = line.querySelector<HTMLElement>('[aria-pressed="true"] > span')
    if (!word) return
    // The buttons are not positioned: the word's offsets are already those of the line.
    const y = word.offsetTop + word.offsetHeight + 3
    mark.style.transform = `translate(${word.offsetLeft}px, ${y}px) scaleX(${word.offsetWidth / 100})`
    // It appears in place and travels only from then on.
    if (!placed) void mark.offsetWidth
    placed = true
    mark.classList.add('travels')
  }

  // The words move when the line wraps, the font arrives or the language changes.
  $effect(() => {
    void chosen
    const observer = new ResizeObserver(place)
    for (const node of [line, ...line.querySelectorAll('button')]) observer.observe(node)
    place()
    return () => observer.disconnect()
  })
</script>

<div class="words" role="group" aria-label={t('lesson.start.showcase.title')} bind:this={line}>
  {#each subjects as s (s.place)}
    <button type="button" data-testid="start-subject" data-place={s.place} aria-pressed={s.place === chosen}
      onclick={() => onchoose(s.place)}>
      <!-- The full name of this one would not fit beside the others. -->
      <span>{s.place === 'ai' ? t('lesson.start.subject.ai') : s.name}</span>
    </button>
  {/each}
  <i class="mark" aria-hidden="true" bind:this={mark}></i>
</div>

<style>
  .words {
    position: relative;
    display: flex;
    flex-wrap: wrap;
    column-gap: var(--space-1);
    margin-inline: calc(-1 * var(--space-2));
  }

  button {
    display: flex;
    align-items: center;
    justify-content: center;
    min-width: var(--hit);
    min-height: max(36px, var(--hit));
    padding: 0 var(--space-2);
    border: 0;
    border-radius: var(--radius-md);
    background: transparent;
    color: var(--text-muted);
    font-size: var(--text-small);
    cursor: pointer;
    transition: color var(--dur-fast) var(--ease-out);
  }

  button[aria-pressed='true'] {
    color: var(--text-strong);
    font-weight: var(--weight-semibold);
  }

  /* 100 px wide and scaled to the word: transform only. */
  .mark {
    position: absolute;
    top: 0;
    left: 0;
    width: 100px;
    height: 2px;
    background: var(--text-strong);
    transform: scaleX(0);
    transform-origin: left;
    pointer-events: none;
  }

  .mark:global(.travels) {
    transition: transform var(--dur-panel) var(--ease-spring);
  }

  @container start (max-width: 640px) {
    .words {
      column-gap: 0;
      margin-inline: -6px;
    }

    button {
      padding: 0 6px;
    }
  }

  @media (hover: hover) {
    button:hover {
      color: var(--text-strong);
    }
  }
</style>
