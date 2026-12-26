// Every setting the learner can look for: the rail filter and Ctrl+K read this list. `id` is the
// `data-setting` mark of the row that shows it.
import { locale, t } from '../../lib/i18n'
import { matches } from './text-match'
import { sectionOf, type PlainKey, type SectionId } from './sections'

export interface Setting {
  id: string
  section: SectionId
  title: PlainKey
  /** Further words a learner may type for it. */
  words: PlainKey
  /** Only the desktop app has it. */
  desktop?: true
  /** Hidden on touch screens: there is no keyboard. */
  keyboard?: true
}

export const SETTINGS: readonly Setting[] = [
  { id: 'answers', section: 'models', title: 'settings.answers.title', words: 'settings.find.answers' },
  { id: 'detected', section: 'models', title: 'settings.detected.title', words: 'settings.find.detected', desktop: true },
  { id: 'providers', section: 'models', title: 'settings.connected.title', words: 'settings.find.providers', desktop: true },
  { id: 'keyring', section: 'models', title: 'settings.keyring.toggle', words: 'settings.find.keyring', desktop: true },
  { id: 'add-provider', section: 'models', title: 'settings.add.title', words: 'settings.find.add', desktop: true },
  { id: 'slots', section: 'models', title: 'settings.slots.title', words: 'settings.find.slots', desktop: true },
  { id: 'claude-ready', section: 'models', title: 'settings.claudeReady.toggle', words: 'settings.find.claudeReady', desktop: true },
  { id: 'meter', section: 'privacy', title: 'settings.meter.title', words: 'settings.find.meter', desktop: true },
  { id: 'theme', section: 'interface', title: 'settings.theme.label', words: 'settings.find.theme' },
  { id: 'meaning', section: 'interface', title: 'settings.meaning.label', words: 'settings.find.meaning' },
  { id: 'language', section: 'interface', title: 'settings.language.label', words: 'settings.find.language' },
  { id: 'grid', section: 'interface', title: 'settings.grid.label', words: 'settings.find.grid' },
  { id: 'mode', section: 'interface', title: 'settings.mode.label', words: 'settings.find.mode' },
  { id: 'shortcuts', section: 'interface', title: 'settings.shortcuts', words: 'settings.find.shortcuts', keyboard: true },
  { id: 'sync', section: 'data', title: 'settings.sync', words: 'settings.find.sync', desktop: true },
  { id: 'storage', section: 'data', title: 'settings.data.storage', words: 'settings.find.storage' },
  { id: 'backup', section: 'data', title: 'settings.data.backup', words: 'settings.find.backup' },
  { id: 'sync-access', section: 'data', title: 'settings.sync.access', words: 'settings.find.syncAccess', desktop: true },
  { id: 'diagnostics', section: 'data', title: 'settings.diagnostics.export', words: 'settings.find.diagnostics', desktop: true },
  { id: 'leaves', section: 'privacy', title: 'settings.privacy.leaves', words: 'settings.find.leaves' },
  { id: 'updates', section: 'privacy', title: 'settings.updates.auto', words: 'settings.find.updates', desktop: true },
  { id: 'version', section: 'privacy', title: 'settings.about.versionName', words: 'settings.find.version' },
  { id: 'licences', section: 'privacy', title: 'settings.about.licences', words: 'settings.find.licences' },
  { id: 'skills', section: 'advanced', title: 'settings.advanced.skills', words: 'settings.find.skills' },
  { id: 'library', section: 'advanced', title: 'settings.advanced.library', words: 'settings.find.library' },
  { id: 'save-test', section: 'advanced', title: 'settings.diagnostics.test', words: 'settings.find.saveTest' },
]

export interface FoundSetting extends Setting {
  label: string
  place: string
}

/**
 * The settings this build shows that hold every word of the query, in the language on screen.
 * A match in the name comes first. An empty query finds nothing: there is nothing to narrow.
 */
export function findSettings(query: string, here: { web: boolean; touch: boolean }): FoundSetting[] {
  if (!query.trim()) return []
  const byName: FoundSetting[] = []
  const byWords: FoundSetting[] = []
  for (const s of SETTINGS) {
    if ((s.desktop && here.web) || (s.keyboard && here.touch)) continue
    const found = { ...s, label: t(s.title), place: t(sectionOf(s.section).title) }
    if (matches(query, found.label, locale.tag)) byName.push(found)
    else if (matches(query, `${found.label} ${t(s.words)} ${found.place}`, locale.tag)) byWords.push(found)
  }
  return [...byName, ...byWords]
}
