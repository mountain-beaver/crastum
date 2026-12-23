// The five sections of Settings: their tab in the router, icon and words. The rail, the narrow
// list, the page header and the search index all read this one list.
import type { IconName } from '../../lib/icons/icons'
import type { MessageKey, ParamsOf } from '../../lib/i18n'

/** A message without placeholders: `t()` takes it alone. */
export type PlainKey = { [K in MessageKey]: ParamsOf<K> extends [] ? K : never }[MessageKey]

export type SectionId = 'models' | 'interface' | 'data' | 'privacy' | 'advanced'

export interface SettingsSection {
  id: SectionId
  icon: IconName
  title: PlainKey
  subtitle: PlainKey
}

export const SECTIONS: readonly SettingsSection[] = [
  // Never the cube: "Models" in the sidebar are the interactive ones.
  { id: 'models', icon: 'wand-sparkles', title: 'settings.section.models', subtitle: 'settings.subtitle.models' },
  { id: 'interface', icon: 'sun', title: 'settings.section.interface', subtitle: 'settings.subtitle.interface' },
  { id: 'data', icon: 'refresh-cw', title: 'settings.section.data', subtitle: 'settings.subtitle.data' },
  { id: 'privacy', icon: 'lock', title: 'settings.section.privacy', subtitle: 'settings.subtitle.privacy' },
  { id: 'advanced', icon: 'sliders-horizontal', title: 'settings.section.advanced', subtitle: 'settings.subtitle.advanced' },
]

/** The section a tab shows; `home` shows the first one where the sections have their rail. */
export function sectionOf(tab: string | null): SettingsSection {
  return SECTIONS.find((s) => s.id === tab) ?? SECTIONS[0]
}
