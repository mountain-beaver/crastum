<script lang="ts">
  // The interactive topics on Start: one highlighted card for the sine topic with a small diagram
  // of the unit circle and its wave, then the remaining built-in topics as compact chips.
  import { content } from '../../lib/bridge/content'
  import type { TopicId } from '../../lib/demo'
  import { t } from '../../lib/i18n'
  import { Icon } from '../../lib/ui'
  import { isSolved, SUBJECT_ICON } from './model'

  interface Props {
    /** Opens a built-in topic. */
    onopen: (topic: TopicId) => void
  }

  let { onopen }: Props = $props()

  const uid = $props.id()

  const topics = $derived(content.topics())
  const sine = $derived(topics.find((tp) => tp.id === 'sine'))
  const rest = $derived(topics.filter((tp) => tp.id !== 'sine'))

  // Geometry of the diagram (viewBox 132 x 84): the circle sits left of the wave, both share the
  // centre line y = 42 and the same amplitude. The point is at 45 degrees on the circle; the wave
  // starts at that height with y = sin(45deg + x) for one full period.
  const W = 132
  const H = 84
  const CX = 30
  const CY = 42
  const R = 20
  const ANGLE = Math.PI / 4
  const PX = CX + R * Math.cos(ANGLE)
  const PY = CY - R * Math.sin(ANGLE)
  const WAVE_X = 60
  const WAVE_END = 128
  const STEPS = 48
  const wavePath = Array.from({ length: STEPS + 1 }, (_, i) => {
    const s = i / STEPS
    const x = WAVE_X + s * (WAVE_END - WAVE_X)
    const y = CY - R * Math.sin(ANGLE + s * 2 * Math.PI)
    return `${i === 0 ? 'M' : 'L'}${x.toFixed(2)} ${y.toFixed(2)}`
  }).join(' ')
</script>

<section class="showcase" aria-labelledby="{uid}-title">
  <h2 id="{uid}-title">{t('lesson.start.showcase.title')}</h2>

  {#if sine}
    <button
      type="button"
      class="card"
      data-testid="start-topic"
      data-topic={sine.id}
      onclick={() => onopen(sine.id)}
    >
      <svg class="drawing" viewBox="0 0 {W} {H}" aria-hidden="true" focusable="false">
        <line x1="4" y1={CY} x2="128" y2={CY} stroke="var(--line-strong)" stroke-width="1" />
        <circle cx={CX} cy={CY} r={R} fill="none" stroke="var(--line-strong)" stroke-width="1.25" />
        <line x1={PX} y1={PY} x2={WAVE_X} y2={PY} stroke="var(--text-muted)" stroke-width="1.25" stroke-dasharray="3 3" />
        <line x1={CX} y1={CY} x2={PX} y2={PY} stroke="var(--flare)" stroke-width="1.75" />
        <path
          d={wavePath}
          fill="none"
          stroke="var(--aqua)"
          stroke-width="1.75"
          stroke-linecap="round"
          stroke-linejoin="round"
        />
        <circle cx={PX} cy={PY} r="2.75" fill="var(--flare)" />
      </svg>
      <span class="copy">
        <span class="title">{sine.title}</span>
        <span class="line">{t('lesson.start.showcase.sine')}</span>
        <span class="badge">{t('lesson.start.showcase.badge')}</span>
      </span>
    </button>
  {/if}

  <ul class="chips">
    {#each rest as tp (tp.id)}
      <li>
        <button
          type="button"
          class="chip"
          data-testid="start-topic"
          data-topic={tp.id}
          onclick={() => onopen(tp.id)}
        >
          <Icon name={SUBJECT_ICON[tp.subject]} class="subject" />
          <span class="chip-title">{tp.title}</span>
          {#if isSolved(tp.id)}
            <span class="solved">
              <Icon name="check" class="tick" />
              <span class="sr-only">{t('lesson.start.solved')}</span>
            </span>
          {/if}
        </button>
      </li>
    {/each}
  </ul>
</section>

<style>
  .showcase {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }

  h2 {
    margin: 0;
    color: var(--text-muted);
    font-size: var(--text-nav);
    font-weight: var(--weight-medium);
  }

  .card {
    display: flex;
    align-items: center;
    gap: var(--space-4);
    width: 100%;
    padding: var(--space-4);
    border: var(--border) solid var(--line-strong);
    border-radius: var(--radius-xl);
    background: var(--surface);
    color: var(--text);
    text-align: left;
    cursor: pointer;
    transition:
      border-color var(--dur-fast) var(--ease-out),
      background-color var(--dur-fast) var(--ease-out);
  }

  .drawing {
    flex: none;
    width: 132px;
    height: auto;
    aspect-ratio: 132 / 84;
  }

  .copy {
    display: flex;
    flex: 1;
    flex-direction: column;
    align-items: flex-start;
    gap: var(--space-1);
    min-width: 0;
  }

  .title {
    color: var(--text-strong);
    font-size: var(--text-h3);
    font-weight: var(--weight-semibold);
    line-height: var(--leading-tight);
    overflow-wrap: anywhere;
  }

  .line {
    color: var(--text-muted);
    font-size: var(--text-small);
    line-height: 1.45;
    overflow-wrap: anywhere;
  }

  .badge {
    max-width: 100%;
    margin-top: var(--space-1);
    padding: 2px var(--space-2);
    border-radius: var(--radius-pill);
    background: var(--flare-soft);
    color: var(--flare);
    font-size: var(--text-meta);
    line-height: 1.4;
    overflow-wrap: anywhere;
  }

  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .chips li {
    max-width: 100%;
  }

  .chip {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    max-width: 100%;
    min-height: 32px;
    padding: 6px var(--space-3);
    border: var(--border) solid var(--line-strong);
    border-radius: var(--radius-pill);
    background: transparent;
    color: var(--text);
    font-size: var(--text-nav);
    line-height: 1.3;
    text-align: left;
    cursor: pointer;
    transition:
      border-color var(--dur-fast) var(--ease-out),
      background-color var(--dur-fast) var(--ease-out);
  }

  .chip :global(.icon) {
    width: var(--icon-sm);
    height: var(--icon-sm);
  }

  .chip :global(.subject) {
    color: var(--text-muted);
  }

  .chip-title {
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .solved {
    display: inline-flex;
    align-items: center;
    color: var(--success);
  }

  @media (pointer: coarse) {
    .chip {
      min-height: var(--hit);
    }
  }

  @media (max-width: 480px) {
    .card {
      gap: var(--space-3);
      padding: var(--space-3);
    }

    .drawing {
      width: 88px;
    }
  }

  @media (hover: hover) {
    .card:hover {
      border-color: var(--control-border-strong);
      background: var(--hover);
    }

    .chip:hover {
      border-color: var(--control-border-strong);
      background: var(--hover);
    }
  }
</style>
