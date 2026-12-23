// Links that leave the app. In the desktop window a new tab goes nowhere, so the host opens
// them in the learner's browser or mail program; it takes only https and mailto (D-103).
import { t } from '../i18n'
import { toast } from '../ui'
import { data } from './app.svelte'
import { tutor } from './tutor.svelte'

/** Opens an address outside the app, and says so when it cannot. */
export async function openExternal(url: string): Promise<void> {
  if (!/^(?:https:\/\/|mailto:)/i.test(url)) {
    toast.show(t('shell.links.onlySafe'), { tone: 'alert' })
    return
  }
  try {
    if (!tutor.port) throw new Error('no host')
    await tutor.port.openLink({ url })
  } catch {
    toast.show(t('shell.links.failed'), { tone: 'alert' })
  }
}

/** Click and middle click on a link meant for a new tab. A browser opens it by itself. */
export function followExternal(e: MouseEvent): void {
  if (data.host !== 'native' || e.defaultPrevented || e.button > 1) return
  const a = e.target instanceof Element ? e.target.closest<HTMLAnchorElement>('a[target="_blank"]') : null
  if (!a) return
  e.preventDefault()
  void openExternal(a.href)
}
