<script lang="ts">
  // AI & Tutor (docs/mvp-v2/DESIGN_SYSTEM.md 4.3, D-127): one phrase says who answers, one list
  // holds every maker, and the rest follows quietly. The web demo has the local tutor only.
  import { onMount, tick, untrack } from 'svelte'
  import { reasonOf, type ProviderView } from '../../lib/bridge/tutor'
  import { data } from '../../lib/data/app.svelte'
  import { auto } from '../../lib/data/auto-connect.svelte'
  import { subscriptions } from '../../lib/data/subscriptions.svelte'
  import { tutor } from '../../lib/data/tutor.svelte'
  import { reasonLine } from '../../lib/data/tutor-text'
  import { locale, t } from '../../lib/i18n'
  import { Button, toast } from '../../lib/ui'
  import Group from './Group.svelte'
  import AdvancedSection from './models/AdvancedSection.svelte'
  import { cards } from './models/cards.svelte'
  import { rememberModels } from './models/catalogue.svelte'
  import { ConnectedActions } from './models/connected.svelte'
  import { cardsOf } from './models/detected.svelte'
  import KeyringCard from './models/KeyringCard.svelte'
  import MakerList from './models/MakerList.svelte'
  import MakerPanel from './models/MakerPanel.svelte'
  import { offlinePatch, phraseOf, rowKeyOf, rowsOf, stepOf, stillBound, type RowKey } from './models/makers'
  import NowPhrase from './models/NowPhrase.svelte'
  import type { Preset } from './models/presets'
  import ProviderForm from './models/ProviderForm.svelte'
  import { draftFromPreset, draftOfProvider, type DraftHost, type ProviderDraft } from './models/provider-save.svelte'
  import RemoveDialog from './models/RemoveDialog.svelte'
  import SkillsRow from './models/SkillsRow.svelte'
  import './models/models.css'

  const web = $derived(data.host === 'web')
  const config = $derived(tutor.config)
  const providers = $derived(config?.providers ?? [])
  const activeId = $derived(tutor.active?.id ?? null)
  const statusOf = (p: ProviderView) => tutor.statusOf(p)

  /** The settings were asked for; still none then means that reading them failed. */
  let read = $state(false)

  async function load() {
    read = false
    await tutor.start()
    await tutor.refreshConfig()
    read = true
  }

  onMount(() => {
    void load()
    void tutor.start().then(() => (tutor.host === 'native' ? Promise.all([cards.detect(), subscriptions.refresh()]) : undefined))
  })

  const list = $derived(
    cardsOf({
      detected: cards.detected,
      looking: cards.looking,
      providers,
      activeId,
      signedOut: (p) => tutor.statusOf(p) === 'signIn',
      programs: auto.programs,
      ollamaDefault: config?.kinds.find((k) => k.kind === 'ollama')?.default_endpoint ?? '',
    }),
  )
  const phrase = $derived(
    phraseOf({
      web,
      read,
      providers: config ? providers : null,
      activeId,
      statusOf,
      cards: list,
      looking: !cards.detected && !cards.failed,
      problem: (kind) => cards.problem(kind),
    }),
  )
  const rows = $derived(rowsOf({ providers, cards: list, statusOf }))
  const others = $derived(rows.filter((r) => r.key !== phrase.row))
  const bound = $derived(
    new Intl.ListFormat(locale.tag, { type: 'conjunction' }).format(
      stillBound(config?.slots ?? { strong: null, cheap: null, vision: null }).flatMap((id) => tutor.provider(id)?.label ?? []),
    ),
  )

  /** The one open row, or the maker of the phrase with its panel shown. */
  let open: RowKey | null = $state(null)
  let root: HTMLElement | undefined = $state()
  let now: NowPhrase | undefined = $state()

  // A new answer closes what was open: the phrase is the news.
  let answering = untrack(() => activeId)
  $effect(() => {
    const id = activeId
    untrack(() => {
      if (answering !== null && id !== null && id !== answering) open = null
      answering = id
    })
  })

  const focusLost = () => {
    const at = document.activeElement
    return !at || at === document.body || !!at.closest('[inert]')
  }

  // What was pressed may leave with the old phrase or with a moved row: the phrase takes over.
  let held = false
  const key = $derived(`${phrase.state}|${phrase.row}`)
  $effect.pre(() => {
    void key
    held = untrack(() => !!root?.contains(document.activeElement) && !document.activeElement?.closest('dialog'))
  })
  $effect(() => {
    void key
    if (held) void tick().then(() => focusLost() && now?.focus())
    held = false
  })

  const host: DraftHost = {
    port: () => tutor.port,
    refresh: () => tutor.refreshConfig(),
    tested: (id, code, models) => {
      tutor.noteTest(id, code)
      const p = tutor.provider(id)
      if (p && models) rememberModels(p, models)
    },
    unseen: (f) => toast.show(t('settings.add.testFailed', { reason: reasonLine(f.code) }), { tone: 'alert' }),
  }
  const actions = new ConnectedActions({ ...host, setActive: (id) => tutor.setActive(id) })

  let sheet: { draft: ProviderDraft; title: string } | null = $state.raw(null)

  function add(preset: Preset) {
    const name = t(`settings.add.${preset.id}`)
    // Custom entries start unnamed; a known service starts with its own name.
    const label = preset.id === 'compatible' || preset.id === 'cli' ? '' : name
    sheet = { draft: draftFromPreset(host, preset, config?.kinds ?? [], label), title: name }
  }

  function edit(p: ProviderView) {
    actions.forget(p.id)
    sheet = { draft: draftOfProvider(host, p), title: p.label }
  }

  const rowButton = (row: string) => root?.querySelector<HTMLElement>(`[data-maker="${row}"]`)

  /** The sheet returns the focus to what opened it; that may have moved into the phrase. */
  async function sheetClosed(id: string) {
    await tick()
    if (!focusLost()) return
    const p = tutor.provider(id)
    const button = p && rowButton(rowKeyOf(p))
    if (button) button.focus({ preventScroll: true })
    else now?.focus()
  }

  function removed(next: string | null, row: RowKey) {
    const beside = next && root?.querySelector<HTMLElement>(`[data-testid="provider-row"][data-id="${next}"] h3`)
    if (beside) return beside.focus({ preventScroll: true })
    // A custom provider's row went with it: the way to add one again takes the focus.
    const button = rowButton(row) ?? (row.startsWith('own:') ? rowButton('other') : null)
    if (button) button.focus({ preventScroll: true })
    else now?.focus()
  }

  let removal: RemoveDialog | undefined = $state()

  /** Escape closes an open panel first; only the next press leaves Settings. */
  function escape(e: KeyboardEvent) {
    if (e.key !== 'Escape' || e.defaultPrevented || !open) return
    const toggle = open === phrase.row ? root?.querySelector<HTMLElement>('[data-testid="answers-manage"]') : rowButton(open)
    const panel = document.getElementById(toggle?.getAttribute('aria-controls') ?? '')
    const at = document.activeElement
    if (!toggle || (at !== toggle && !panel?.contains(at))) return
    e.preventDefault()
    open = null
    toggle.focus({ preventScroll: true })
  }

  function keys(node: HTMLElement) {
    node.addEventListener('keydown', escape)
    return () => node.removeEventListener('keydown', escape)
  }

  async function goOffline() {
    const port = tutor.port
    if (!port || !config) return
    try {
      const slots = await port.slotsSet(offlinePatch(config.slots))
      tutor.config = { ...config, slots, active: slots.cheap }
    } catch (e) {
      toast.show(reasonLine(reasonOf(e)), { tone: 'alert' })
      await tutor.refreshConfig()
    }
  }
</script>

{#snippet own(key: RowKey)}
  {@const row = rows.find((r) => r.key === key)}
  {#if row}
    <MakerPanel
      maker={row.maker}
      providers={row.providers}
      card={stepOf(phrase) ? null : row.card}
      {actions}
      onadd={add}
      onedit={edit}
      onremove={(p) => removal?.ask(p)}
    />
  {/if}
{/snippet}

<div class="models" bind:this={root} {@attach keys}>
  <NowPhrase
    bind:this={now}
    {phrase}
    {actions}
    {activeId}
    {bound}
    open={!!phrase.row && open === phrase.row}
    onmore={() => (open = open === phrase.row ? null : phrase.row)}
    onedit={edit}
    onoffline={() => void goOffline()}
    onretry={() => void load()}
    panel={own}
  />

  {#if web}
    <div class="later">
      <Group title={t('settings.models.skills')}>
        <SkillsRow />
      </Group>
    </div>
  {:else}
    <section class="makers" aria-labelledby="makers-h" data-setting="add-provider">
      <h2 class="sr-only" id="makers-h">{t('settings.makers.list')}</h2>
      <MakerList rows={others} bind:open {actions} onadd={add} onedit={edit} onremove={(p) => removal?.ask(p)} />
      <div class="look" data-setting="detected">
        <Button
          variant="quiet"
          size="sm"
          icon="refresh-cw"
          data-testid="detected-refresh"
          aria-busy={cards.looking}
          aria-disabled={cards.looking}
          onclick={() => void cards.detect()}
        >
          {cards.looking ? t('settings.detected.looking') : t('settings.makers.lookAgain')}
        </Button>
        <p class="sr-only" role="status">{cards.looking ? t('settings.detected.looking') : ''}</p>
        {#if cards.failed}<p class="m-bad" role="alert">{t('settings.detected.failed')}</p>{/if}
      </div>
    </section>
    <div class="later">
      <KeyringCard />
      <AdvancedSection />
    </div>
    <RemoveDialog bind:this={removal} {actions} onremoved={removed} />
    {#if sheet}
      {#key sheet}
        <ProviderForm draft={sheet.draft} title={sheet.title} onclose={(id) => void sheetClosed(id)} />
      {/key}
    {/if}
  {/if}
</div>

<style>
  .makers {
    margin-top: var(--space-8);
    border-radius: var(--radius-lg);
  }

  .look {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2) var(--space-3);
    margin-top: var(--space-1);
    border-radius: var(--radius-md);
  }

  .look :global(.btn) {
    max-width: 100%;
    margin-left: -10px;
    text-align: left;
    white-space: normal;
  }

  /* Quieter than the list: no boxes, the words on the same left edge. */
  .later {
    margin-top: var(--space-10);
  }

  .later :global(.group-box) {
    border: 0;
    background: transparent;
  }

  .later :global(.group-box > * + *) {
    border-top: 0;
  }

  .later :global(.group-title) {
    padding: 0;
    color: var(--text-muted);
    font-weight: var(--weight-regular);
  }

  .later :global(.setting),
  .later :global(.group-box .row),
  .later :global(summary) {
    padding-inline: 0;
  }

  .later :global(.name),
  .later :global(.m-title),
  .later :global(.row .title) {
    color: var(--text);
  }

  .later :global(* ~ .m-section) {
    margin-top: var(--space-2);
  }
</style>
