// Shell layout state: desktop sidebar (expanded or collapsed, remembered) and, below 960 px,
// the drawer (closed on every load). Also the open state of the search dialog.
import { demoStorage } from '../lib/demo/storage'

export const COMPACT_QUERY = '(max-width: 959px)'

class Layout {
  compact = $state(false)
  expanded = $state(true)
  drawerOpen = $state(false)
  searchOpen = $state(false)
  shortcutsOpen = $state(false)

  /** Whether the sidebar is shown right now (as a column or as the drawer). */
  readonly sidebarOpen: boolean = $derived(this.compact ? this.drawerOpen : this.expanded)

  constructor() {
    if (typeof window === 'undefined') return
    this.expanded = demoStorage.get('sidebar') !== 'collapsed'
    const mq = window.matchMedia(COMPACT_QUERY)
    this.compact = mq.matches
    mq.addEventListener('change', () => {
      this.compact = mq.matches
      this.drawerOpen = false
    })
  }

  setExpanded(expanded: boolean) {
    this.expanded = expanded
    demoStorage.set('sidebar', expanded ? 'expanded' : 'collapsed')
  }
}

export const layout = new Layout()
