<script lang="ts">
  interface Props {
    checked?: boolean
    /** Accessible name. Shown beside the switch unless `hideLabel` (then a Row title labels it visually). */
    label: string
    hideLabel?: boolean
    disabled?: boolean
    onchange?: (checked: boolean) => void
    id?: string
    testid?: string
    /** Extra data attributes (for example the skill a row's switch belongs to). */
    skill?: string
  }

  let { checked = $bindable(false), label, hideLabel = false, disabled = false, onchange, id, testid, skill }: Props = $props()

  function toggle() {
    checked = !checked
    onchange?.(checked)
  }
</script>

<button
  {id}
  type="button"
  role="switch"
  class="switch"
  aria-checked={checked}
  aria-label={hideLabel ? label : undefined}
  {disabled}
  data-testid={testid}
  data-skill={skill}
  onclick={toggle}
>
  <span class="track" aria-hidden="true"><span class="thumb"></span></span>
  {#if !hideLabel}<span class="text">{label}</span>{/if}
</button>

<style>
  .switch {
    display: inline-flex;
    align-items: center;
    gap: 10px;
    min-height: var(--hit);
    min-width: var(--hit);
    padding: 0;
    border: 0;
    background: transparent;
    color: var(--text);
    font-size: var(--text-nav);
    cursor: pointer;
  }

  .track {
    position: relative;
    width: 32px;
    height: 18px;
    border: var(--border) solid var(--control-border);
    border-radius: var(--radius-pill);
    background: var(--switch-off);
    transition:
      background-color var(--dur-fast) var(--ease-out),
      border-color var(--dur-fast) var(--ease-out);
  }

  .thumb {
    position: absolute;
    top: 2px;
    left: 2px;
    width: 12px;
    height: 12px;
    border-radius: 50%;
    background: var(--switch-thumb-off);
    transition:
      transform var(--dur-base) var(--ease-out),
      background-color var(--dur-fast) var(--ease-out);
  }

  [aria-checked='true'] .track {
    border-color: var(--accent);
    background: var(--accent);
  }

  [aria-checked='true'] .thumb {
    transform: translateX(14px);
    background: var(--switch-thumb);
  }

  .switch:focus-visible {
    border-radius: var(--radius-sm);
  }

  .switch:disabled {
    opacity: 0.45;
    cursor: default;
  }

  @media (hover: hover) {
    .switch[aria-checked='false']:hover:not(:disabled) .track {
      border-color: var(--control-border-strong);
    }
  }
</style>
