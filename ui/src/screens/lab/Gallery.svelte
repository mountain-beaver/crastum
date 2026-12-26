<script lang="ts">
  import { content } from '../../lib/bridge/content'
  import { t } from '../../lib/i18n'
  import { Icon } from '../../lib/ui'
  import Field from '../../lib/ui/Field.svelte'
  import { matches } from '../settings/text-match'
  import Preview from './Preview.svelte'
  import type { ModelId } from './strip'
  import { topicText } from './topic-text'

  let { onopen }: { onopen: (id: ModelId) => void } = $props()
  const subjects = ['math', 'physics', 'cs'] as const
  const icons = { math: 'sigma', physics: 'orbit', cs: 'code-xml' } as const
  const groups = $derived(subjects.map((subject) => {
    const ids: ModelId[] = content.topics().filter((topic) => topic.subject === subject).map((topic) => topic.id)
    if (subject === 'math') ids.push('solids')
    return { subject, label: t(`shell.subject.${subject}`), cards: ids.map(id => ({ id, ...topicText(id) })) }
  }))
  let filter = $state<string>('all')
  let query = $state('')
  let hover = $state<ModelId>()
  let focused = $state<ModelId>()
  const visible = $derived(groups.filter(g => filter === 'all' || filter === g.subject).map(g => ({
    ...g, cards: g.cards.filter(c => !query.trim() || matches(query, [g.label, c.title, c.description].join(' '))),
  })).filter(g => g.cards.length))
</script>

<div class="tools">
  <div class="filters" role="group" aria-label={t('lab.subject')}>
    <button type="button" aria-pressed={filter === 'all'} onclick={() => filter = 'all'}>{t('lab.all')}</button>
    {#each groups as g (g.subject)}
      <button type="button" class={g.subject} aria-pressed={filter === g.subject} onclick={() => filter = g.subject}>
        <Icon name={icons[g.subject]} />{g.label}<span>{g.cards.length}</span>
      </button>
    {/each}
  </div>
  <div class="search">
    <Icon name="search" />
    <Field compact label={t('lab.find')} placeholder={t('lab.find')} bind:value={query} />
  </div>
</div>

{#each visible as g (g.subject)}
  <section class={g.subject}>
    <h2><Icon name={icons[g.subject]} />{g.label}<span>{g.cards.length}</span></h2>
    <div class="cards">
      {#each g.cards as c (c.id)}
        <button type="button" class="card" data-preview={c.id}
          onpointerenter={() => hover = c.id} onpointerleave={() => hover = undefined}
          onfocus={() => focused = c.id} onblur={() => focused = undefined} onclick={() => onopen(c.id)}>
          <Preview id={c.id} playing={hover === c.id || focused === c.id} />
          <strong>{c.title}</strong>
          <small>{c.description}</small>
        </button>
      {/each}
    </div>
  </section>
{:else}
  <p role="status">{t('lab.none')}</p>
{/each}

<style>
  .math { --subject: var(--subject-mathematics); }
  .physics { --subject: var(--subject-physics); }
  .cs { --subject: var(--subject-computing); }
  .tools, .filters, h2, button {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    flex-wrap: wrap;
  }
  .tools { justify-content: space-between; }
  .filters { gap: 2px; }
  h2, button {
    font-size: var(--text-nav);
    color: var(--text-strong);
  }
  h2 {
    margin: 20px 0 10px;
    font-weight: var(--weight-semibold);
  }
  span, small, p { color: var(--text-muted); font-size: var(--text-meta); }
  p { padding: var(--space-6); text-align: center; }
  :global(.icon) { color: var(--subject, var(--text-muted)); }
  button {
    border: 0;
    background: transparent;
    border-radius: var(--radius-md);
    min-height: max(36px, var(--hit));
    padding: 0 12px;
    cursor: pointer;
    transition: background-color var(--dur-fast) var(--ease-out);
  }
  @media (hover: hover) {
    button:hover { background: var(--hover); }
    .card:hover { background: var(--surface-raised); }
  }
  button[aria-pressed='true'] { background: var(--pressed); font-weight: var(--weight-semibold); }
  .search { position: relative; width: 240px; }
  .search :global(.icon) { position: absolute; left: 12px; top: 50%; transform: translateY(-50%); pointer-events: none; }
  .search :global(input) { padding-left: 36px; border-color: var(--line-strong); background: var(--surface); }
  .cards { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 12px; }
  .card {
    display: flex;
    flex-flow: column nowrap;
    align-items: stretch;
    text-align: left;
    gap: 0;
    overflow-wrap: anywhere;
    padding: 0 0 14px;
    overflow: hidden;
    border-radius: var(--radius-xl);
    background: var(--surface);
    border: var(--border) solid var(--line);
    color: var(--plot);
  }
  .card[data-preview='sine'] { color: var(--projection); }
  .card[data-preview='solids'], .card[data-preview='parabola'] { color: var(--subject-physics); }
  .card[data-preview='harmonic'] { color: var(--subject-languages); }
  .card[data-preview='powers-of-two'] { color: var(--subject-mathematics); }
  strong, small { padding-inline: 13px; line-height: 1.4; }
  strong { margin: 12px 0 3px; color: var(--text-strong); font-weight: var(--weight-medium); }
  @media (max-width: 1100px) {
    .cards { grid-template-columns: repeat(2, minmax(0, 1fr)); }
  }
  @media (max-width: 799px) {
    .search { width: 100%; }
    button { padding: 0 9px; gap: 6px; font-size: 13px; }
    .filters { gap: 0; }
  }
</style>
