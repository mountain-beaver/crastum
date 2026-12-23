<script lang="ts">
  // Internal UI kit (`?route=kit`): every primitive in its main states. Used by the browser
  // tests (ui/tests/e2e/test_kit.py) and by screen agents as a live reference. Not in navigation.
  import { formatCoordinate } from '../../lib/format'
  import { t } from '../../lib/i18n'
  import {
    Button,
    Chip,
    DataTable,
    Dialog,
    Empty,
    IconButton,
    Kbd,
    Page,
    Row,
    Segmented,
    Sheet,
    Switch,
    Tag,
    toast,
  } from '../../lib/ui'

  let grid = $state(true)
  let solid: 'cylinder' | 'cone' = $state('cylinder')
  let scale: 'linear' | 'log' = $state('linear')
  let preference = $state(true)
  let dialogOpen = $state(false)
  let sheetOpen = $state(false)
  let result = $state('')

  const rows = [0, 30, 55, 90, 180, 270, 360].map((deg) => ({
    angle: `${deg}°`,
    height: formatCoordinate(Math.sin((deg * Math.PI) / 180)).replace('-', '−'),
  }))
</script>

<Page title={t('common.kit.title')} subtitle={t('common.kit.subtitle')}>
  <section aria-labelledby="kit-buttons">
    <h2 id="kit-buttons">{t('common.kit.buttons')}</h2>
    <div class="line">
      <Button variant="primary" iconEnd="arrow-right">{t('common.kit.primary')}</Button>
      <Button icon="sliders-horizontal">{t('common.kit.secondary')}</Button>
      <Button variant="ghost">{t('common.kit.ghost')}</Button>
      <Button variant="quiet" icon="lightbulb">{t('common.kit.quiet')}</Button>
      <Button disabled>{t('common.kit.disabled')}</Button>
      <IconButton icon="rotate-ccw" label={t('common.kit.resetView')} />
      <IconButton icon="table" label={t('common.kit.dataTableButton')} />
    </div>
  </section>

  <section aria-labelledby="kit-controls">
    <h2 id="kit-controls">{t('common.kit.controls')}</h2>
    <div class="line">
      <Switch bind:checked={grid} label={t('common.kit.graphGrid')} />
      <Segmented
        bind:value={solid}
        label={t('common.kit.solid')}
        options={[
          { value: 'cylinder', label: t('common.kit.cylinder') },
          { value: 'cone', label: t('common.kit.cone') },
        ]}
      />
      <Segmented
        bind:value={scale}
        mode="pressed"
        size="sm"
        label={t('common.kit.scale')}
        options={[
          { value: 'linear', label: t('common.kit.linear') },
          { value: 'log', label: t('common.kit.log') },
        ]}
      />
    </div>
  </section>

  <section aria-labelledby="kit-chips">
    <h2 id="kit-chips">{t('common.kit.chips')}</h2>
    <div class="line">
      <Chip>45°</Chip>
      <Chip state="correct">90°</Chip>
      <Chip state="wrong">180°</Chip>
      <Chip state="selected">270°</Chip>
      <Tag tone="current">{t('common.kit.tagCurrent')}</Tag>
      <Tag>{t('common.kit.tagNext')}</Tag>
      <Tag>{t('common.kit.tagLocked')}</Tag>
      <Tag tone="warning">{t('common.kit.tagRequired')}</Tag>
      <span class="keys">{t('common.kit.searchShortcut')} <Kbd keys={['mod', 'K']} /></span>
    </div>
  </section>

  <section aria-labelledby="kit-rows">
    <h2 id="kit-rows">{t('common.kit.rows')}</h2>
    <Row
      icon="check"
      tone="success"
      title={t('common.kit.rowSlope')}
      fact={t('common.kit.rowSlopeFact')}
      progress={1}
      onclick={() => (result = t('common.kit.rowSlope'))}
    />
    <Row
      icon="book-open"
      tone="accent"
      title={t('common.kit.rowParabola')}
      fact={t('common.kit.rowParabolaFact')}
      progress={0.4}
      tag={{ label: t('common.kit.tagCurrent'), tone: 'current' }}
      current
      onclick={() => (result = t('common.kit.rowParabola'))}
    />
    <Row icon="messages-square" title={t('common.kit.rowPreference')} fact={t('common.kit.rowPreferenceFact')}>
      {#snippet right()}
        <Switch bind:checked={preference} label={t('common.kit.rowPreference')} hideLabel />
      {/snippet}
    </Row>
  </section>

  <section aria-labelledby="kit-empty">
    <h2 id="kit-empty">{t('common.kit.empty')}</h2>
    <Empty
      title={t('common.kit.emptyTitle')}
      line={t('common.kit.emptyLine')}
      action={{ label: t('common.kit.emptyAction'), onclick: () => (result = t('common.kit.emptyAction')) }}
    />
  </section>

  <section aria-labelledby="kit-table">
    <h2 id="kit-table">{t('common.kit.table')}</h2>
    <DataTable
      caption={t('common.kit.tableCaption')}
      columns={[
        { key: 'angle', label: t('common.kit.tableAngle'), numeric: true },
        { key: 'height', label: t('common.kit.tableHeight'), numeric: true },
      ]}
      {rows}
      rowHeader="angle"
      current={2}
    />
  </section>

  <section aria-labelledby="kit-overlays">
    <h2 id="kit-overlays">{t('common.kit.overlays')}</h2>
    <div class="line">
      <Button onclick={() => (dialogOpen = true)}>{t('common.kit.openDialog')}</Button>
      <Button onclick={() => (sheetOpen = true)}>{t('common.kit.openSheet')}</Button>
      <Button onclick={() => toast.show(t('common.kit.toastSaved'))}>{t('common.kit.showToast')}</Button>
      <Button
        onclick={() =>
          toast.show(t('common.kit.toastFailed'), { tone: 'alert', action: { label: t('action.retry'), run: () => {} } })}
        >{t('common.kit.showAlert')}</Button
      >
    </div>
    <p class="result" data-testid="kit-result" role="status">{result}</p>
  </section>
</Page>

<Dialog bind:open={dialogOpen} title={t('common.kit.dialogTitle')} description={t('common.kit.dialogBody')}>
  {#snippet footer()}
    <Button
      data-initial-focus
      onclick={() => {
        result = t('common.kit.kept')
        dialogOpen = false
      }}>{t('action.keepWorking')}</Button
    >
    <Button
      variant="primary"
      onclick={() => {
        result = t('common.kit.discarded')
        dialogOpen = false
      }}>{t('action.discard')}</Button
    >
  {/snippet}
</Dialog>

<Sheet bind:open={sheetOpen} title={t('common.kit.sheetTitle')}>
  <section class="sheet-section">
    <h3>{t('common.kit.sheetWhen')}</h3>
    <p>{t('common.kit.sheetWhenBody')}</p>
  </section>
  <section class="sheet-section">
    <h3>{t('common.kit.sheetCheck')}</h3>
    <p>{t('common.kit.sheetCheckBody')}</p>
  </section>
  <Switch bind:checked={preference} label={t('common.kit.rowPreference')} />
  {#snippet footer()}
    <Button onclick={() => (sheetOpen = false)}>{t('action.done')}</Button>
  {/snippet}
</Sheet>

<style>
  section {
    margin-bottom: var(--space-8);
  }

  h2 {
    margin-bottom: var(--space-3);
    color: var(--text-muted);
    font-size: var(--text-meta);
    font-weight: var(--weight-medium);
  }

  .line {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
  }

  .keys {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    color: var(--text-muted);
    font-size: var(--text-meta);
  }

  .result {
    min-height: 1.6em;
    margin-top: var(--space-2);
    color: var(--text-muted);
  }

  .sheet-section {
    padding: var(--space-3) 0;
    border-bottom: var(--border) solid var(--line);
  }

  .sheet-section:first-child {
    padding-top: 0;
  }

  h3 {
    margin-bottom: 2px;
    font-size: var(--text-nav);
    font-weight: var(--weight-semibold);
  }

  .sheet-section p {
    color: var(--text-muted);
  }

  .sheet-section + :global(.switch) {
    margin-top: var(--space-3);
  }
</style>
