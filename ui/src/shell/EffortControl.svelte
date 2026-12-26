<script lang="ts">
  // How long the chosen model thinks: steps on one track, a radio group for keys and screen
  // readers, a drag for the pointer. "Default" names the level the app then asks for, if any.
  import type { Effort } from '../lib/bridge/tutor'
  import { t } from '../lib/i18n'
  import { defaultHintOf, EFFORT_KEYS, stepAt, stepByKey } from './model-switcher'

  interface Props {
    efforts: Effort[]
    value: Effort | null
    /** The level used without a choice: null for the provider's own, absent while not known. */
    fallback?: Effort | null
    /** The model the level is set for. */
    model: string
    saving: boolean
    onpick: (effort: Effort | null) => void
    /** Enter: the choice is made. */
    onconfirm: () => void
  }
  let { efforts, value, fallback, model, saving, onpick, onconfirm }: Props = $props()

  const uid = $props.id()
  /** The step under a pointer that is still down. */
  let drag = $state<number | null>(null)
  let track: HTMLDivElement | undefined = $state()
  const at = $derived(drag ?? (value ? efforts.indexOf(value) : -1))
  const shown = $derived(efforts[at])
  const hint = $derived(shown ? EFFORT_KEYS[shown][1] : defaultHintOf(fallback))
  const unset = $derived(fallback ? t('shell.model.effort.defaultIs', { level: t(EFFORT_KEYS[fallback][0]) }) : t('shell.model.effort.default'))
  const radios = () => [...(track?.querySelectorAll<HTMLButtonElement>('[role="radio"]') ?? [])]

  function pick(effort: Effort | null) {
    if (effort !== value) onpick(effort)
  }

  function step(e: PointerEvent): number {
    const box = track!.getBoundingClientRect()
    return stepAt(e.clientX, box.left, box.width, efforts.length)
  }

  function down(e: PointerEvent) {
    if (e.button !== 0) return
    e.preventDefault()
    track!.setPointerCapture(e.pointerId)
    drag = step(e)
    radios()[drag]?.focus({ preventScroll: true })
  }

  function up() {
    if (drag === null) return
    const effort = efforts[drag]
    drag = null
    pick(effort)
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.ctrlKey || e.metaKey || e.altKey) return
    const next = stepByKey(e.key, at, efforts.length)
    if (e.key === 'Enter') onconfirm()
    else if (next === null) return
    else {
      radios()[next]?.focus()
      pick(efforts[next])
    }
    e.preventDefault()
    e.stopPropagation()
  }
</script>

<div class="effort" data-testid="model-effort">
  <div class="head">
    <span class="title"><span id="{uid}-t">{t('shell.model.effort')}</span> <span class="for">{model}</span></span>
    <button type="button" class="default" aria-pressed={value === null} data-testid="effort-default" onclick={() => pick(null)}>
      {t('shell.model.effort.default')}
    </button>
  </div>
  <p class="level">
    <strong>{shown ? t(EFFORT_KEYS[shown][0]) : unset}</strong>
    <span id="{uid}-h">{hint ? t(hint) : ''}</span>
    <span class="saving" role="status">{saving ? t('shell.model.saving') : ''}</span>
  </p>
  <!-- The radios inside take the keys; the group only follows a held pointer. -->
  <div bind:this={track} class="track" class:none={at < 0} class:dragging={drag !== null} role="radiogroup" tabindex="-1"
    aria-labelledby="{uid}-t" style:--n={efforts.length} style:--i={Math.max(at, 0)} {onkeydown}
    onpointerdown={down} onpointermove={(e) => { if (drag !== null) drag = step(e) }} onpointerup={up}
    onpointercancel={() => (drag = null)}>
    <span class="fill" aria-hidden="true"></span>
    {#each efforts as effort, i (effort)}
      <button type="button" role="radio" aria-checked={i === at} aria-label={t(EFFORT_KEYS[effort][0])}
        aria-describedby={i === at ? `${uid}-h` : undefined} tabindex={i === Math.max(at, 0) ? 0 : -1}
        data-effort={effort} class:on={i <= at} onclick={() => pick(effort)}>
        <span class="dot" aria-hidden="true"></span>
      </button>
    {/each}
    <span class="knob" aria-hidden="true"><span></span></span>
  </div>
  <div class="ends" aria-hidden="true">
    <span>{t('shell.model.effort.faster')}</span>
    <span>{t('shell.model.effort.deeper')}</span>
  </div>
</div>

<style>
  .effort {
    --track: 32px;
    margin: 0 var(--space-2) var(--space-2);
    padding: var(--space-2) var(--space-3) var(--space-2);
    border-radius: var(--radius-lg);
    background: var(--surface-raised);
  }
  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
  }
  .title {
    min-width: 0;
    overflow: hidden;
    color: var(--text-muted);
    font-size: var(--text-meta);
    font-weight: var(--weight-medium);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .for {
    margin-inline-start: var(--space-1);
    font-weight: var(--weight-regular);
  }
  .default {
    flex: none;
    min-height: max(26px, var(--hit));
    margin-inline-end: calc(-1 * var(--space-1));
    padding: 0 var(--space-3);
    border: 0;
    border-radius: var(--radius-pill);
    background: var(--surface);
    color: var(--text-muted);
    font-size: var(--text-meta);
    cursor: pointer;
    transition:
      background-color var(--dur-fast) var(--ease-out),
      color var(--dur-fast) var(--ease-out);
  }
  .default[aria-pressed='true'] {
    background: var(--pressed);
    color: var(--text-strong);
  }
  .level {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    column-gap: var(--space-2);
    margin: 0 0 var(--space-2);
    color: var(--text-muted);
    font-size: var(--text-meta);
    overflow-wrap: anywhere;
  }
  .level strong {
    color: var(--text-strong);
    font-size: var(--text-h2);
    font-weight: var(--weight-semibold);
    letter-spacing: var(--tracking-h2);
  }
  .saving {
    margin-inline-start: auto;
  }
  .track {
    position: relative;
    display: grid;
    grid-template-columns: repeat(var(--n), minmax(0, 1fr));
    height: var(--track);
    border-radius: var(--radius-pill);
    background: var(--bg);
    cursor: pointer;
    touch-action: none;
    user-select: none;
  }
  .fill {
    position: absolute;
    inset: 0;
    border-radius: var(--radius-pill);
    background: var(--accent);
    clip-path: inset(0 calc((var(--n) - var(--i) - 1) * 100% / var(--n)) 0 0 round var(--radius-pill));
    transition:
      clip-path var(--dur-panel) var(--ease-spring),
      opacity var(--fade-fast) var(--ease-out);
  }
  [role='radio'] {
    position: relative;
    display: grid;
    place-items: center;
    min-width: 0;
    padding: 0;
    border: 0;
    border-radius: var(--radius-pill);
    background: transparent;
    cursor: pointer;
  }
  .dot {
    width: 5px;
    height: 5px;
    border-radius: var(--radius-pill);
    background: var(--text-muted);
    transition: background-color var(--dur-fast) var(--ease-out);
  }
  .on .dot {
    background: var(--on-primary);
  }
  .knob {
    position: absolute;
    inset: 0 auto 0 0;
    display: grid;
    place-items: center;
    width: calc(100% / var(--n));
    pointer-events: none;
    transform: translateX(calc(var(--i) * 100%));
    transition:
      transform var(--dur-panel) var(--ease-spring),
      opacity var(--fade-fast) var(--ease-out);
  }
  .knob span {
    width: calc(var(--track) - 10px);
    height: calc(var(--track) - 10px);
    border-radius: var(--radius-pill);
    background: var(--switch-thumb-off);
    box-shadow: 0 0 0 2px var(--scrim), var(--shadow-1);
    transition: transform var(--dur-fast) var(--ease-out);
  }
  .dragging .knob span {
    transform: scale(1.15);
  }
  .none .fill,
  .none .knob {
    opacity: 0;
  }
  .ends {
    display: flex;
    justify-content: space-between;
    margin-top: var(--space-1);
    color: var(--text-muted);
    font-size: var(--text-tiny);
  }
  @media (hover: hover) {
    .default:hover {
      background: var(--hover);
      color: var(--text-strong);
    }
  }
  @media (pointer: coarse), (max-width: 649px) {
    .effort {
      --track: 44px;
    }
  }
</style>
