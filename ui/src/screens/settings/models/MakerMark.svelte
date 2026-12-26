<script lang="ts">
  // The mark of one maker. The size is set by whoever shows it (`--mark-size`).
  import type { MakerId } from './makers'
  import { CLAUDE, GEMINI, OLLAMA, OPENAI, OPENCODE } from './marks'

  /** `maker` null: a service of the learner's own, shown by the first letter of its name. */
  let { maker, label = '' }: { maker: MakerId | null; label?: string } = $props()
  const uid = $props.id()
</script>

<span class="mark" data-mark={maker ?? 'letter'} aria-hidden="true">
  {#if maker === 'claude'}
    <svg viewBox="0 0 24 24"><path d={CLAUDE.d} fill={CLAUDE.fill} /></svg>
  {:else if maker === 'openai'}
    <svg viewBox="0 0 24 24" fill="currentColor" fill-rule="evenodd"><path d={OPENAI} /></svg>
  {:else if maker === 'gemini'}
    <svg viewBox="0 0 24 24">
      <defs>
        {#each GEMINI.gradients as g, i}
          <linearGradient id="{uid}-{i}" gradientUnits="userSpaceOnUse" x1={g.line[0]} y1={g.line[1]} x2={g.line[2]} y2={g.line[3]}>
            {#each g.stops as s}
              <stop offset={s.at} stop-color={s.color} stop-opacity={s.opacity} />
            {/each}
          </linearGradient>
        {/each}
      </defs>
      <path d={GEMINI.d} fill={GEMINI.fill} />
      {#each GEMINI.gradients as _, i}
        <path d={GEMINI.d} fill="url(#{uid}-{i})" />
      {/each}
    </svg>
  {:else if maker === 'opencode'}
    <svg viewBox="0 0 24 24" fill="currentColor" fill-rule="evenodd"><path d={OPENCODE} /></svg>
  {:else if maker === 'ollama'}
    <svg viewBox="0 0 24 24" fill="currentColor" fill-rule="evenodd"><path d={OLLAMA} /></svg>
  {:else if maker === 'openrouter'}
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linejoin="round">
      <path d="M2 12h4c4 0 5-5.5 9-5.5h3M6 12c4 0 5 5.5 9 5.5h3" />
      <path d="M17 3l5 3.5-5 3.5zM17 14l5 3.5-5 3.5z" fill="currentColor" stroke="none" />
    </svg>
  {:else if maker === 'other'}
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
      <path d="M4 5h16v14H4zM7.5 9.5l3 2.5-3 2.5M13 15h4" />
    </svg>
  {:else}
    <b>{Array.from(label.trim())[0]?.toUpperCase()}</b>
  {/if}
</span>

<style>
  .mark {
    display: inline-grid;
    place-items: center;
    flex: none;
    width: var(--mark-size, 20px);
    height: var(--mark-size, 20px);
    color: var(--text-strong);
    line-height: 1;
  }

  svg {
    width: 100%;
    height: 100%;
  }

  b {
    display: grid;
    place-items: center;
    width: 100%;
    height: 100%;
    border-radius: var(--radius-sm);
    background: var(--pressed);
    font-size: calc(var(--mark-size, 20px) * 0.56);
    font-weight: var(--weight-semibold);
  }
</style>
