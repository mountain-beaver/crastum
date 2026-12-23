<script lang="ts">
  // Reasoning and confidence on an answer (D-62): a quiet row under the answer controls,
  // filled before the verdict (Check, Next, a choice), never required and never graded.
  // Confidence is a radiogroup of 1 to 5 with one tab stop (arrows move, Delete clears, a
  // second press on the chosen level clears it); "How did you think?" opens a text field.
  // On landscape phones (480 px tall or less) the whole block starts as that one button, so
  // the answer row keeps its height next to the explorer; opened, it shows both controls.
  // `quiet` starts that way at any size.
  import { MediaQuery } from 'svelte/reactivity'
  import { t } from '../i18n'
  import { tooltip } from './tooltip'
  import Icon from '../icons/Icon.svelte'
  import { CONFIDENCE_LEVELS, MAX_REASONING, type Confidence, type EvidenceDraft } from '../data/evidence'

  interface Props {
    draft: EvidenceDraft
    disabled?: boolean
    /** Starts as the one button at any height (Review: one centre of attention). */
    quiet?: boolean
  }

  let { draft = $bindable(), disabled = false, quiet = false }: Props = $props()
  const uid = $props.id()
  let buttons: HTMLButtonElement[] = $state([])
  let field: HTMLTextAreaElement | undefined = $state()
  const compact = new MediaQuery('max-height: 480px')
  const showLevels = $derived(!(quiet || compact.current) || draft.open || draft.confidence !== null)

  const levelName = (n: Confidence) => t(`common.evidence.level.${n}`)
  const tabStop = $derived(draft.confidence ?? 1)

  function choose(n: Confidence | null, focus = false) {
    draft.confidence = n
    if (focus && n !== null) buttons[n - 1]?.focus()
  }

  function onkeydown(e: KeyboardEvent, n: Confidence) {
    const next =
      e.key === 'ArrowRight' || e.key === 'ArrowUp'
        ? Math.min(5, n + 1)
        : e.key === 'ArrowLeft' || e.key === 'ArrowDown'
          ? Math.max(1, n - 1)
          : e.key === 'Home'
            ? 1
            : e.key === 'End'
              ? 5
              : 0
    if (next) {
      e.preventDefault()
      choose(next as Confidence, true)
    } else if (e.key === 'Delete' || e.key === 'Backspace') {
      e.preventDefault()
      choose(null)
    }
  }

  async function toggle() {
    draft.open = !draft.open
    if (draft.open) {
      await Promise.resolve()
      field?.focus()
    }
  }
</script>

<div class="evidence" class:open={draft.open} role="group" aria-label={t('common.evidence.label')} data-testid="evidence">
  <div class="row">
    {#if showLevels}
    <span class="label" id="{uid}-conf">{t('common.evidence.confidence')}</span>
    <div class="levels" role="radiogroup" aria-labelledby="{uid}-conf" data-testid="evidence-confidence" data-value={draft.confidence ?? ''}>
      {#each CONFIDENCE_LEVELS as n (n)}
        {@const on = draft.confidence === n}
        <button
          bind:this={buttons[n - 1]}
          type="button"
          role="radio"
          aria-checked={on}
          aria-label={t('common.evidence.levelName', { n, name: levelName(n) })}
          {@attach tooltip(levelName(n))}
          tabindex={n === tabStop ? 0 : -1}
          class:on
          {disabled}
          onclick={() => choose(on ? null : n)}
          onkeydown={(e) => onkeydown(e, n)}>{n}</button
        >
      {/each}
    </div>
    {#if draft.confidence}<span class="value" aria-hidden="true">{levelName(draft.confidence)}</span>{/if}
    {/if}
    <button type="button" class="toggle" aria-expanded={draft.open} aria-controls="{uid}-why" {disabled} data-testid="evidence-toggle" onclick={toggle}>
      <span class="icon" aria-hidden="true"><Icon name="notebook-pen" /></span>
      <span class="text">{t('common.evidence.toggle')}</span>
    </button>
  </div>
  {#if draft.open}
    <div class="why" id="{uid}-why">
      <label class="sr-only" for="{uid}-text">{t('common.evidence.reasoning')}</label>
      <textarea
        bind:this={field}
        id="{uid}-text"
        rows="2"
        maxlength={MAX_REASONING}
        placeholder={t('common.evidence.placeholder')}
        aria-describedby="{uid}-note"
        {disabled}
        data-testid="evidence-reasoning"
        bind:value={draft.reasoning}
      ></textarea>
      <p class="note" id="{uid}-note">{t('common.evidence.note')}</p>
    </div>
  {/if}
</div>

<style>
  .evidence {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  /* In an answer row (flex), the open reasoning field takes a line of its own. */
  .evidence.open {
    flex-basis: 100%;
  }

  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2) var(--space-3);
  }

  .label,
  .value {
    color: var(--text-muted);
    font-size: var(--text-meta);
  }

  .value {
    min-width: 5em;
  }

  .levels {
    display: inline-flex;
    gap: 2px;
    padding: 2px;
    border: var(--border) solid var(--line-strong);
    border-radius: var(--radius-md);
  }

  .levels button {
    min-width: 28px;
    min-height: 24px;
    padding: 0 6px;
    border: 0;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--text-muted);
    font-size: var(--text-meta);
    font-variant-numeric: tabular-nums;
    cursor: pointer;
    transition:
      background-color var(--dur-fast) var(--ease-out),
      color var(--dur-fast) var(--ease-out);
  }

  /* Chosen: filled surface and full-strength text, never colour alone. */
  .levels button.on {
    background: var(--selected);
    color: var(--text-strong);
    font-weight: var(--weight-semibold);
  }

  .toggle {
    padding: 2px 4px;
    border: 0;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--text-muted);
    font-size: var(--text-meta);
    text-decoration: underline;
    text-decoration-color: var(--line-strong);
    text-underline-offset: 3px;
    cursor: pointer;
    transition: color var(--dur-fast) var(--ease-out);
  }

  @media (hover: hover) {
    .levels button:not(.on):not(:disabled):hover {
      background: var(--hover);
      color: var(--text);
    }

    .toggle:not(:disabled):hover {
      color: var(--text);
    }
  }

  @media (pointer: coarse) {
    .levels button,
    .toggle {
      min-height: var(--hit);
    }

    .levels button {
      min-width: var(--hit);
    }
  }

  .toggle .icon {
    display: none;
  }

  /* Landscape phones: the row stays one line next to the explorer. The question is the
     group's name and the toggle an icon, both still named for assistive tech. */
  @media (max-height: 480px) {
    .toggle .text {
      position: absolute;
      width: 1px;
      height: 1px;
      overflow: hidden;
      clip-path: inset(50%);
      white-space: nowrap;
    }

    .toggle {
      display: inline-grid;
      place-items: center;
      min-width: var(--hit);
      text-decoration: none;
    }

    .toggle .icon {
      display: inline-grid;
    }
  }

  .why {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    max-width: 560px;
    animation: why-in var(--fade-fast) var(--ease-out);
  }

  @keyframes why-in {
    from {
      opacity: 0;
    }
  }

  textarea {
    width: 100%;
    min-height: 56px;
    padding: var(--space-2) var(--space-3);
    border: var(--border) solid var(--control-border);
    border-radius: var(--radius-md);
    background: var(--surface-raised);
    color: var(--text);
    font: inherit;
    font-size: var(--text-small);
    resize: vertical;
  }

  .note {
    color: var(--text-muted);
    font-size: var(--text-tiny);
  }
</style>
