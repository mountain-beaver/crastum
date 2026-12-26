<script lang="ts">
  import type { Subject } from '../lib/bridge/places'
  import { places } from '../lib/data/places.svelte'
  import { t } from '../lib/i18n'
  import Menu from '../lib/ui/Menu.svelte'
  import { moveTargets } from './move-targets'

  interface Props {
    anchor: HTMLButtonElement
    title: string
    /** Where the topic is now: not offered again by "Move to…". */
    place?: { subject: string; folder_id?: string | null }
    pinned: boolean
    focus: 'first' | 'last'
    /** What only a topic of the learner has: a ready lesson is moved, never renamed or deleted. */
    own?: { rename: () => void; pin: () => void; remove: () => void; exportFile?: () => void }
    onmove: (subject: Subject, id: string | null) => void
    onclose: (returnFocus: boolean) => void
  }

  let { anchor, title, place, pinned, focus, own, onmove, onclose }: Props = $props()
  let moving = $state(false)
  const actions = $derived([
    ...(own ? [
      { id: 'topic-rename', label: t('shell.topic.rename'), run: own.rename },
      { id: 'topic-pin', label: t(pinned ? 'shell.topic.unpin' : 'shell.topic.pin'), run: own.pin },
    ] : []),
    ...(places.port ? [{ id: 'topic-move', label: t('shell.place.move'), run: () => { moving = true } }] : []),
    ...(own?.exportFile ? [{ id: 'topic-export', label: t('shell.topic.export'), run: own.exportFile }] : []),
    ...(own ? [{ id: 'topic-delete', label: t('shell.topic.delete'), danger: true, run: own.remove }] : []),
  ])
  const targets = $derived(moveTargets((subject, folder) => onmove(subject, folder), place))
</script>

{#key moving}
  <Menu {anchor} {onclose} focus={moving ? 'first' : focus} items={moving ? targets : actions}
    label={moving ? t('shell.place.move') : t('shell.topic.actions', { title })} />
{/key}
