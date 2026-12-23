// The quick light/dark switch of the header and Ctrl+K. It goes the same way as the theme control
// of Settings, so the two never disagree.
import { data } from '../lib/data/app.svelte'
import { demoStorage } from '../lib/demo/storage'
import { t } from '../lib/i18n'
import { theme } from '../lib/theme/theme.svelte'
import { toast } from '../lib/ui'
import { storage } from '../screens/settings/storage.svelte'

/** The name of the action, in the language on screen. */
export function themeAction(): string {
  return t(theme.scheme === 'dark' ? 'shell.theme.toLight' : 'shell.theme.toDark')
}

export function toggleTheme() {
  const next = theme.scheme === 'dark' ? 'light' : 'dark'
  const before = demoStorage.get('theme')
  if (!theme.set(next)) toast.show(t('settings.theme.notSaved'), { tone: 'alert' })
  else storage.noteTheme(next, before)
  if (!data.failure) void data.setPrefs({ theme: next })
}
