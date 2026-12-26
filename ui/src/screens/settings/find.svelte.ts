// The search of Settings as the rail, Ctrl+K and the page share it: what is typed in the rail and
// the row that was chosen and waits to be shown.
import { router } from '../../lib/router/router.svelte'
import type { Setting } from './search-index'

class SettingsFind {
  /** The rail's filter. */
  query = $state('')
  /** The `data-setting` mark to scroll to and highlight; the page takes it. */
  target: string | null = $state(null)

  open(setting: Pick<Setting, 'id' | 'section'>) {
    this.query = ''
    router.go('settings', setting.section)
    this.target = setting.id
  }
}

export const find = new SettingsFind()
