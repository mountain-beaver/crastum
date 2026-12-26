<script lang="ts">
  // The model's sample table with the current row marked: the same state as the picture, readable
  // without it. Every number comes from the core.
  import { content } from '../../../lib/bridge/content'
  import type { Topic } from '../../../lib/demo'
  import { t } from '../../../lib/i18n'
  import { DataTable } from '../../../lib/ui'
  import { num, snap } from '../format'
  import type { LessonThread } from '../state.svelte'

  interface Props {
    id: string
    topic: Topic
    thread: LessonThread
  }

  let { id, topic, thread }: Props = $props()

  const range = $derived(topic.range)
  const labels = $derived(content.lesson(topic.id).scene.table.columns)
  const settled = $derived(content.sceneState(topic.id, snap(thread.value, range.step, range.min, range.max), thread.shift))
  const columns = $derived(labels.map((label, i) => ({ key: i === 0 ? 'input' : `v${i}`, label, numeric: true })))
  const rows = $derived(
    settled.rows.map((r) => {
      const row: Record<string, string> = { input: num(r.input) }
      r.values.forEach((v, i) => (row[`v${i + 1}`] = num(v)))
      return row
    }),
  )
  const current = $derived(settled.rows.findIndex((r) => r.current))
</script>

<div {id}>
  <DataTable caption={t('lesson.scene.tableCaption', { scene: t(`lab.scene.${topic.id}`) })} {columns} {rows} rowHeader="input" {current} />
</div>
