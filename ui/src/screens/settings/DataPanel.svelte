<script lang="ts">
  // Data & Sync: what is stored and synced, backup export, restore with a preview and keep /
  // merge / replace, the bucket, and the diagnostics file (D3, D25).
  // Backups go through the content port: the desktop host opens its own file dialogs and
  // writes SQLite; the web demo downloads and reads a file of its browser store.
  import { tick } from 'svelte'
  import type { Inventory, RestoreMode, RestorePreview } from '../../lib/bridge/wire'
  import { BACKUP_MAX_BYTES } from '../../lib/bridge/webstore'
  import { data } from '../../lib/data/app.svelte'
  import { createAppHost } from '../../lib/bridge/app-host'
  import { toPortError } from '../../lib/bridge/port'
  import { errorLine } from '../../lib/data/errors'
  import { relativeTime } from '../../lib/format'
  import { demoStorage } from '../../lib/demo/storage'
  import { router } from '../../lib/router/router.svelte'
  import { tutor } from '../../lib/data/tutor.svelte'
  import { theme } from '../../lib/theme/theme.svelte'
  import { spoken, t, type Say } from '../../lib/i18n'
  import { Button, Dialog, Icon, toast } from '../../lib/ui'
  import { prediction } from '../lab/core.svelte'
  import { stopReplies } from '../lesson/replies'
  import { resetLessonThreads } from '../lesson/state.svelte'
  import { mapStore } from '../plan/map.svelte'
  import { topicMaps } from '../plan/overview.svelte'
  import { review } from '../practice/review.svelte'
  import { practice } from '../practice/practice.svelte'
  import { facts } from './facts.svelte'
  import Group from './Group.svelte'
  import SettingRow from './SettingRow.svelte'
  import { storage } from './storage.svelte'
  import SyncSection from './SyncSection.svelte'

  let fileInput: HTMLInputElement | undefined = $state()
  let importButton: HTMLButtonElement | undefined = $state()
  let message: Say = $state.raw('')
  let preview = $state<RestorePreview | null>(null)
  let dialogOpen = $state(false)
  let busy = $state(false)
  let saving = $state(false)
  let statusEl: HTMLElement | undefined = $state()
  /** Counts of the learner's data in the store, read when the panel opens and after changes. */
  const inventory = $derived<Inventory | null>(facts.inventory)

  $effect(() => {
    void data.threads
    void data.notes
    void data.results
    void facts.readInventory()
  })

  /** The Retry button leaves when saving works again: focus goes to the status it belonged to (E8). */
  async function retryFromStatus() {
    storage.retry()
    await tick()
    statusEl?.focus()
  }

  /** `places`: also count folders and plans (on both sides of a restore once either has some). */
  const hasPlaces = (i: Inventory) => !!(i.folders || i.goals)
  function line(i: Inventory, places = hasPlaces(i)) {
    const counts = t('settings.data.inventory', { threads: i.threads, attempts: i.attempts, notes: i.notes, runs: i.assessment_runs })
    return places ? `${counts} · ${t('settings.data.places', { folders: i.folders ?? 0, goals: i.goals ?? 0 })}` : counts
  }
  const statusTitle = $derived(
    data.failure
      ? data.failure.title
      : storage.status === 'saved'
        ? data.host === 'web'
          ? t('settings.data.statusBrowser')
          : t('settings.data.statusSaved')
        : storage.status === 'failed'
          ? t('settings.data.statusFailed')
          : t('settings.data.statusUnavailable'),
  )
  const statusFact = $derived(
    data.failure
      ? data.failure.body
      : storage.status === 'saved'
        ? inventory
          ? line(inventory)
          : ''
        : storage.status === 'failed'
          ? t('settings.data.failedFact')
          : t('settings.data.unavailableFact'),
  )
  const healthy = $derived(!data.failure && storage.status === 'saved')

  function fail(e: unknown) {
    message = () => errorLine(e)
    toast.show(errorLine(e), { tone: 'alert' })
  }

  async function exportBackup() {
    if (busy) return
    busy = true
    try {
      const saved = await data.attempt((p) => p.backupExport())
      const name = saved?.file_name
      message = name ? () => t('settings.data.exportedFile', { name }) : () => t('settings.data.exportCancelled')
    } catch (e) {
      fail(e)
    } finally {
      busy = false
    }
  }

  async function showPreview(source?: { text: string; bytes: number }) {
    busy = true
    message = ''
    try {
      const p = await data.attempt((port) => port.backupPreview(source))
      if (!p) {
        message = () => t('settings.import.cancelled')
        return
      }
      preview = p
      dialogOpen = true
    } catch (e) {
      fail(e)
    } finally {
      busy = false
    }
  }

  /** Native: the host's own file dialog. Web: the browser's file picker. */
  function chooseBackup() {
    if (busy) return
    if (data.host === 'native') void showPreview()
    else fileInput?.click()
  }

  async function onfile(e: Event) {
    const input = e.currentTarget as HTMLInputElement
    const file = input.files?.[0]
    input.value = ''
    if (!file) return
    const text = file.size > BACKUP_MAX_BYTES ? '' : await file.text().catch(() => '')
    await showPreview({ text, bytes: file.size })
  }

  let decided = false

  /** A restored theme is shown at once and kept for the next first paint. */
  function syncTheme() {
    const want = data.prefs.theme
    if (want === theme.preference) return
    const before = demoStorage.get('theme')
    if (theme.set(want)) storage.noteTheme(want, before)
  }

  async function restore(mode: RestoreMode) {
    const p = preview
    if (!p || busy) return
    busy = true
    decided = true
    try {
      // No reply of the old data is written into the restored one.
      await stopReplies()
      const receipt = await data.attempt((port) => port.backupRestore({ token: p.token, mode }))
      if (receipt.changed) {
        await data.reload()
        syncTheme()
        resetLessonThreads()
        // Stage 04 screens keep what they last read: none of it belongs to the restored profile.
        review.reset()
        prediction.reset()
        mapStore.reset()
        topicMaps.reset()
        practice.sync()
        router.settle()
        data.noteReplaced()
        void tutor.refreshGenerated()
        const done = () => t(mode === 'replace' ? 'settings.import.replaced' : 'settings.import.merged')
        message = done
        toast.show(done())
      } else {
        message = () => t('settings.import.kept')
      }
      preview = null
      dialogOpen = false
    } catch (e) {
      fail(e)
      decided = false
    } finally {
      busy = false
    }
  }

  /** Every way out of the dialog without a choice keeps the current data (and frees the staged file). */
  function onclosed() {
    if (!decided && preview) {
      void data.call((p) => p.backupDiscard(), { quiet: true })
      message = () => t('settings.import.kept')
      preview = null
    }
    decided = false
    importButton?.focus()
  }

  const conflicts = $derived(preview?.conflicts.total ?? 0)
  const places = $derived(!!preview && (hasPlaces(preview.current) || hasPlaces(preview.incoming)))
  async function saveDiagnostics() {
    if (saving) return
    saving = true
    try {
      const file = await createAppHost().diagnosticsExport()
      if (file) toast.show(t('settings.diagnostics.saved', { name: file.file_name }))
    } catch (e) {
      toast.show(errorLine(toPortError(e)), { tone: 'alert' })
    } finally {
      saving = false
    }
  }

  const exported = $derived(preview && preview.exported_utc ? relativeTime(new Date(preview.exported_utc), new Date(data.now)) : '')
</script>

{#snippet local()}
  <div class="status" data-setting="storage" data-testid="storage-status" data-status={healthy ? 'saved' : 'failed'} tabindex="-1" bind:this={statusEl}>
    <span class="mark" class:bad={!healthy} aria-hidden="true">
      <Icon name={healthy ? 'circle-check' : 'circle-alert'} />
    </span>
    <div class="text">
      <p class="name">{statusTitle}</p>
      <p class="fact mono" data-testid="storage-fact">{statusFact}</p>
    </div>
    {#if storage.status !== 'saved' && !data.failure}
      <Button size="sm" onclick={retryFromStatus}>{t('settings.data.retry')}</Button>
    {/if}
  </div>
  <SettingRow id="backup" wide title={t('settings.data.backup')} fact={t('settings.data.backupFact')}>
    {#snippet control()}
      <Button icon="download" disabled={busy} data-testid="backup-export" onclick={exportBackup}>{t('settings.data.export')}</Button>
      <Button icon="upload" disabled={busy} bind:element={importButton} data-testid="backup-import" onclick={chooseBackup}
        >{t('settings.data.import')}</Button
      >
    {/snippet}
  </SettingRow>
{/snippet}

{#if data.host === 'native'}
  <SyncSection {local} />
{:else}
  <Group title={t('settings.data.local')}>
    {@render local()}
  </Group>
{/if}

<input
  bind:this={fileInput}
  class="file"
  type="file"
  accept=".json,application/json"
  aria-label={t('settings.data.importFile')}
  tabindex="-1"
  data-testid="backup-file"
  onchange={onfile}
/>
<p class="message" role="status" aria-atomic="true" data-testid="data-message">{spoken(message)}</p>

{#if data.host === 'native'}
  <Group title={t('settings.support')}>
    <SettingRow id="diagnostics" title={t('settings.diagnostics.export')} fact={t('settings.diagnostics.exportFact')}>
      {#snippet control()}
        <Button icon="download" disabled={saving} data-testid="diagnostics-export" onclick={saveDiagnostics}>{t('settings.diagnostics.exportButton')}</Button>
      {/snippet}
    </SettingRow>
  </Group>
{:else}
  <p class="only">{t('settings.data.desktopOnly')}</p>
{/if}

<Dialog
  bind:open={dialogOpen}
  title={t('settings.import.title')}
  description={conflicts ? t('settings.import.conflict', { count: conflicts }) : t('settings.import.noConflict', { count: preview ? preview.merge_adds.threads + preview.merge_adds.notes + preview.merge_adds.attempts + (preview.merge_adds.folders ?? 0) + (preview.merge_adds.goals ?? 0) : 0 })}
  onclose={onclosed}
>
  {#if preview}
    <dl class="compare" data-testid="restore-preview">
      <div>
        <dt>{t('settings.import.current')}</dt>
        <dd data-testid="preview-current">{line(preview.current, places)}</dd>
      </div>
      <div>
        <dt>{t('settings.import.backup')}{#if exported} · {exported}{/if}</dt>
        <dd data-testid="preview-incoming">{line(preview.incoming, places)}</dd>
      </div>
    </dl>
    <p class="help">{t('settings.import.mergeHelp')} {t('settings.import.replaceHelp')}</p>
    {#if conflicts}
      <Button variant="ghost" size="sm" icon="download" onclick={exportBackup}>{t('settings.import.downloadFirst')}</Button>
    {/if}
  {/if}
  {#snippet footer()}
    <Button data-initial-focus disabled={busy} data-testid="restore-keep" onclick={() => restore('keep')}>{t('settings.import.keep')}</Button>
    <Button disabled={busy} data-testid="restore-merge" onclick={() => restore('merge')}>{t('settings.import.merge')}</Button>
    <Button variant="primary" disabled={busy} data-testid="restore-replace" onclick={() => restore('replace')}>{t('settings.import.replace')}</Button>
  {/snippet}
</Dialog>

<style>
  .status {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-3);
    padding: 14px var(--space-4);
  }

  .mark {
    display: grid;
    flex: none;
    color: var(--success);
  }

  .mark.bad {
    color: var(--warning);
  }

  .text {
    flex: 1 1 200px;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .name {
    color: var(--text-strong);
    font-size: var(--text-small);
    font-weight: var(--weight-medium);
  }

  .fact {
    margin-top: 2px;
    color: var(--text-muted);
    font-size: var(--text-meta);
  }

  .mono {
    font-family: var(--font-mono);
    font-variant-numeric: tabular-nums;
  }

  .file {
    display: none;
  }

  .message {
    padding: var(--space-1) 2px 0;
    color: var(--text-muted);
    font-size: var(--text-meta);
  }

  .message:not(:empty) {
    padding-block: var(--space-2) 0;
  }

  .only {
    margin-top: var(--space-4);
    padding: 0 2px;
    color: var(--text-muted);
    font-size: var(--text-meta);
  }

  .compare {
    display: grid;
    gap: var(--space-2);
    margin: 0;
  }

  .compare > div {
    padding: var(--space-2) var(--space-3);
    border: var(--border) solid var(--line);
    border-radius: var(--radius-md);
  }

  dt {
    color: var(--text-muted);
    font-size: var(--text-meta);
    font-weight: var(--weight-medium);
  }

  dd {
    margin: 2px 0 0;
    font-size: var(--text-small);
  }

  .help {
    margin: var(--space-3) 0 var(--space-2);
    color: var(--text-muted);
    font-size: var(--text-meta);
  }
</style>
