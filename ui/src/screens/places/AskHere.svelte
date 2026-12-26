<script lang="ts">
  // The composer of Start on a place page: the topic it opens is filed here.
  import type { Subject } from '../../lib/bridge/places'
  import { content } from '../../lib/bridge/content'
  import type { StartMode } from '../../lib/data/initial-prompt'
  import { places } from '../../lib/data/places.svelte'
  import { demoStorage } from '../../lib/demo/storage'
  import { router } from '../../lib/router/router.svelte'
  import AskField from '../start/AskField.svelte'

  let { subject, folder, label }: { subject: Subject; folder: string | null; label: string } = $props()

  const uid = $props.id()
  let text = $state('')
  let mode: StartMode = $state(demoStorage.get('startMode') === 'guided' ? 'guided' : 'explain')
  let busy = false

  function onmode(next: StartMode) {
    mode = next
    demoStorage.set('startMode', next)
  }

  async function send() {
    const words = text.trim()
    if (busy || !words) return
    busy = true
    const own = await content.startTopic({ text: words, mode })
    // A refused move is shown; the topic stays where the learner can move it from.
    if (own) await places.move(own.id, subject, folder)
    busy = false
    if (!own) return
    text = ''
    router.openThread(own.id)
  }
</script>

<div data-testid="place-ask">
  <span class="sr-only" id={uid}>{label}</span>
  <AskField bind:value={text} {mode} {onmode} labelledby={uid} placeholder={label} onsubmit={() => void send()} />
</div>
