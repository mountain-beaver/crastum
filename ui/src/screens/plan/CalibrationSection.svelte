<script lang="ts">
  // Plan › Confidence: results against stated confidence (D-62): the core's calibration summary (`calibration`).
  // A table per topic (answers with a confidence, right, mean confidence, sure but wrong,
  // unsure but right) and one simple chart: the share of answers right at each confidence
  // level, all topics together. One series, so no legend; bars in the plot colour on a quiet
  // track, values in text colours; each bar has a tooltip and the chart has a table view.
  import { tick, untrack } from 'svelte'
  import type { TopicCalibration } from '../../lib/bridge/wire'
  import { data } from '../../lib/data/app.svelte'
  import { tutor } from '../../lib/data/tutor.svelte'
  import { CONFIDENCE_LEVELS } from '../../lib/data/evidence'
  import { formatNumber, t } from '../../lib/i18n'
  import { Button, DataTable, Empty, Segmented, tooltip } from '../../lib/ui'
  import { topicOfPack } from '../practice/practice.svelte'
  import { content } from '../../lib/bridge/content'
  import Section from './Section.svelte'

  let topics = $state.raw<TopicCalibration[] | null>(null)
  let failed = $state(false)
  let view: 'chart' | 'table' = $state('chart')

  let retrying = $state(false)
  let root: HTMLDivElement | undefined = $state()

  async function load() {
    // Quiet: a failure is shown in the section with a retry, not as a toast.
    const read = await data.call((p) => p.calibration(), { quiet: true })
    failed = read === null
    if (read) topics = read
  }

  // Again when the learner's data changes (a restore, a sync).
  $effect(() => {
    void data.details
    untrack(() => void load())
  })

  async function retry() {
    if (retrying) return
    retrying = true
    await load()
    retrying = false
    if (failed) return
    // The Retry button left with the error line.
    await tick()
    root?.focus({ preventScroll: true })
  }

  const shown = $derived((topics ?? []).filter((x) => x.answered > 0))
  const nameOf = (pack: string) => {
    const tp = topicOfPack(pack)
    if (tp) return content.topic(tp)?.title ?? pack
    if (pack === 'atlas.solids') return t('plan.map.lab')
    return tutor.generatedPack(pack)?.title ?? pack
  }
  const pct = (correct: number, answered: number) => (answered > 0 ? Math.round((correct / answered) * 100) : 0)
  const levelName = (n: number) => t(`common.evidence.level.${n as 1 | 2 | 3 | 4 | 5}`)

  /** Answers and right answers per confidence level, all topics. */
  const levels = $derived(
    CONFIDENCE_LEVELS.map((n) => {
      let answered = 0
      let correct = 0
      for (const tp of shown)
        for (const l of tp.levels)
          if (l.confidence === n) {
            answered += l.answered
            correct += l.correct
          }
      // Ideal share at each level: 1 is 20% right, 5 is 100% (a reference mark, not a grade).
      return { n, answered, correct, share: pct(correct, answered), ideal: n * 20 }
    }),
  )

  const topicColumns = [
    { key: 'topic', label: t('plan.calibration.col.topic') },
    { key: 'answered', label: t('plan.calibration.col.answered'), numeric: true },
    { key: 'right', label: t('plan.calibration.col.right'), numeric: true },
    { key: 'confidence', label: t('plan.calibration.col.confidence'), numeric: true },
    { key: 'sureWrong', label: t('plan.calibration.col.sureWrong'), numeric: true },
    { key: 'unsureRight', label: t('plan.calibration.col.unsureRight'), numeric: true },
  ]
  const topicRows: Record<string, string>[] = $derived(
    shown.map((x) => ({
      topic: nameOf(x.topic),
      answered: String(x.answered),
      right: t('plan.calibration.percent', { n: pct(x.correct, x.answered) }),
      confidence: t('plan.calibration.mean', { n: formatNumber(x.mean_confidence, { minimumFractionDigits: 1, maximumFractionDigits: 1 }) }),
      sureWrong: String(x.sure_but_wrong),
      unsureRight: String(x.unsure_but_right),
    })),
  )
  const levelColumns = [
    { key: 'level', label: t('plan.calibration.col.level') },
    { key: 'answered', label: t('plan.calibration.col.answered'), numeric: true },
    { key: 'share', label: t('plan.calibration.col.share'), numeric: true },
  ]
  const levelRows: Record<string, string>[] = $derived(
    levels.map((l) => ({
      level: t('plan.calibration.levelName', { n: l.n, name: levelName(l.n) }),
      answered: String(l.answered),
      share: l.answered ? t('plan.calibration.percent', { n: l.share }) : '–',
    })),
  )
</script>

<div class="confidence" tabindex="-1" bind:this={root}>
{#if failed}
  <Section title={t('plan.calibration.title')}>
    <div class="card failed" data-testid="calibration-error">
      <p class="error" role="alert">{t('plan.calibration.error')}</p>
      <div><Button size="sm" onclick={() => void retry()}>{t('action.retry')}</Button></div>
    </div>
  </Section>
{:else if topics}
  <Section title={t('plan.calibration.title')} lead={shown.length ? t('plan.calibration.lead') : undefined}>
    {#if shown.length}
      <div class="calibration" data-testid="calibration">
        <div data-testid="calibration-table">
          <DataTable caption={t('plan.calibration.caption')} columns={topicColumns} rows={topicRows} rowHeader="topic" />
        </div>

        <div class="chart-card" class:card={view === 'chart'}>
        <div class="chart-head">
          <h3>{t('plan.calibration.chart')}</h3>
          <Segmented
            size="sm"
            label={t('plan.calibration.view')}
            bind:value={view}
            options={[
              { value: 'chart', label: t('plan.calibration.viewChart'), icon: 'chart-no-axes-column' },
              { value: 'table', label: t('plan.calibration.viewTable'), icon: 'table' },
            ]}
          />
        </div>
        {#if view === 'chart'}
          <div class="chart" role="list" aria-label={t('plan.calibration.chart')} data-testid="calibration-chart">
            {#each levels as l (l.n)}
              {@const label = l.answered
                ? t('plan.calibration.bar', { n: l.n, correct: l.correct, answered: l.answered, ideal: l.ideal })
                : t('plan.calibration.barNone', { n: l.n })}
              <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
              <div class="col" role="listitem" tabindex="0" aria-label={label} {@attach tooltip(label)} data-testid="calibration-bar" data-level={l.n} data-share={l.answered ? l.share : ''}>
                <span class="value" aria-hidden="true">{l.answered ? t('plan.calibration.percent', { n: l.share }) : '–'}</span>
                <span class="track" aria-hidden="true">
                  {#if l.answered}<span class="bar" style:height="{Math.max(l.share, 1)}%"></span>{/if}
                  <span class="ideal" style:bottom="{l.ideal}%" data-testid="calibration-ideal"></span>
                </span>
                <span class="tick" aria-hidden="true">{l.n}</span>
                <span class="count" aria-hidden="true">{t('plan.calibration.count', { n: l.answered })}</span>
              </div>
            {/each}
          </div>
          <p class="axis">{t('plan.calibration.axis')} · {t('plan.calibration.ideal')}</p>
        {:else}
          <DataTable caption={t('plan.calibration.levelCaption')} columns={levelColumns} rows={levelRows} rowHeader="level" />
        {/if}
        </div>
      </div>
    {:else}
      <Empty title={t('plan.calibration.empty')} line={t('plan.calibration.emptyLine')} />
    {/if}
  </Section>
{:else}
  <p class="loading" role="status">{t('plan.calibration.loading')}</p>
{/if}
</div>

<style>
  .card {
    min-width: 0;
    padding: var(--space-4) var(--space-5);
    border: var(--border) solid var(--line-strong);
    border-radius: var(--radius-2xl);
    background: var(--surface);
  }

  .chart-card {
    display: flex;
    flex-direction: column;
    gap: var(--space-5);
  }

  .loading {
    color: var(--text-muted);
    font-size: var(--text-small);
  }

  @media (max-width: 649px) {
    .card {
      padding: var(--space-3);
    }
  }

  .failed {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }

  .error {
    color: var(--danger);
    font-size: var(--text-small);
  }

  .calibration {
    display: flex;
    flex-direction: column;
    gap: var(--space-5);
  }

  .chart-head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
  }

  h3 {
    color: var(--text-strong);
    font-size: var(--text-small);
    font-weight: var(--weight-medium);
  }

  .chart {
    display: grid;
    grid-template-columns: repeat(5, minmax(0, 1fr));
    gap: var(--space-3);
    max-width: 480px;
    height: 196px;
  }

  .col {
    display: grid;
    grid-template-rows: auto 1fr auto auto;
    justify-items: center;
    gap: var(--space-1);
    border-radius: var(--radius-sm);
  }

  .value,
  .tick,
  .count {
    color: var(--text-muted);
    font-size: var(--text-tiny);
    font-variant-numeric: tabular-nums;
  }

  .value {
    color: var(--text);
  }

  /* Thin marks on a recessive track, anchored to the baseline with rounded data ends. */
  .track {
    position: relative;
    display: flex;
    align-items: flex-end;
    width: 20px;
    height: 100%;
    border-bottom: var(--border) solid var(--line-strong);
  }

  /* Ideal share: a short tick across the track, in the control boundary colour (3:1). */
  .ideal {
    position: absolute;
    left: -6px;
    right: -6px;
    height: 0;
    border-top: 2px dashed var(--control-border);
  }

  .bar {
    width: 100%;
    border-radius: 4px 4px 0 0;
    background: var(--plot);
  }

  .axis {
    color: var(--text-muted);
    font-size: var(--text-meta);
  }
</style>
