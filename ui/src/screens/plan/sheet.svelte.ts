// The topic sheet shows the map `mapStore.pack` names (also set by the lesson header through
// `mapStore.open`); this adds the task whose answers are open in it.
import { mapStore } from './map.svelte'

class TopicSheet {
  task: string | null = $state(null)
  /** The list of maps is complete: a pack missing from it does not exist. */
  listed = $state(false)

  open(packId: string, task: string | null = null) {
    this.task = task
    mapStore.choose(packId)
  }

  close() {
    this.task = null
    mapStore.pack = null
  }
}

export const topicSheet = new TopicSheet()
