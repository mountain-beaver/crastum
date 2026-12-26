// The facts Settings shows in more than one place: what the store holds, and whether the sync,
// the release check and the model settings could be read.
import type { Inventory } from '../../lib/bridge/wire'
import { data } from '../../lib/data/app.svelte'
import { sync } from '../../lib/data/sync.svelte'
import { updates } from '../../lib/data/updates.svelte'

class SettingsFacts {
  /** Counts of the learner's data in the store. */
  inventory: Inventory | null = $state.raw(null)
  syncFailed = $state(false)

  async readInventory() {
    const st = await data.call((p) => p.storeStatus(), { quiet: true })
    this.inventory = st?.inventory ?? null
  }

  /** What the rail and the narrow list need beyond what the app already watches. */
  async load() {
    await this.readInventory()
    if (data.host !== 'native') return
    void updates.load()
    try {
      await sync.load()
      this.syncFailed = false
    } catch {
      this.syncFailed = true
    }
  }
}

export const facts = new SettingsFacts()
