<script lang="ts">
  // Appearance & Language: theme and language, how lessons behave, and the keyboard.
  import { data } from '../../lib/data/app.svelte'
  import { demoStorage } from '../../lib/demo/storage'
  import { t } from '../../lib/i18n'
  import { theme, type ThemePreference } from '../../lib/theme/theme.svelte'
  import type { Locale } from '../../lib/bridge/wire'
  import { Kbd, Segmented, Switch, toast } from '../../lib/ui'
  import Group from './Group.svelte'
  import { prefs, type LessonMode } from './prefs.svelte'
  import SettingRow from './SettingRow.svelte'
  import { storage } from './storage.svelte'
  import { LANGUAGE_NAMES } from './summary'

  const themeOptions: { value: ThemePreference; label: string }[] = $derived([
    { value: 'auto', label: t('settings.theme.auto') },
    { value: 'dark', label: t('settings.theme.dark') },
    { value: 'light', label: t('settings.theme.light') },
  ])
  const languageOptions: { value: Locale; label: string }[] = $derived([
    { value: 'auto', label: t('settings.language.auto') },
    { value: 'ru', label: LANGUAGE_NAMES.ru },
    { value: 'en', label: LANGUAGE_NAMES.en },
  ])
  const modeOptions: { value: LessonMode; label: string }[] = $derived([
    { value: 'guided', label: t('settings.mode.guided') },
    { value: 'solo', label: t('settings.mode.solo') },
  ])
  const shortcuts: { label: string; keys: string[] }[] = $derived([
    { label: t('settings.shortcut.search'), keys: ['mod', 'K'] },
    { label: t('settings.shortcut.newSession'), keys: ['alt', 'N'] },
    { label: t('settings.shortcut.sidebar'), keys: ['mod', 'B'] },
    { label: t('settings.shortcut.settings'), keys: ['mod', ','] },
    { label: t('settings.shortcut.find'), keys: ['/'] },
    { label: t('settings.shortcut.send'), keys: ['enter'] },
    { label: t('settings.shortcut.newLine'), keys: ['shift', 'enter'] },
    { label: t('settings.shortcut.close'), keys: ['escape'] },
  ])

  function chooseTheme(v: ThemePreference) {
    const before = demoStorage.get('theme')
    if (!theme.set(v)) toast.show(t('settings.theme.notSaved'), { tone: 'alert' })
    else storage.noteTheme(v, before)
    // The learner's preferences in the store follow (a restore or another device reads them there).
    void data.setPrefs({ theme: v })
  }
</script>

<Group title={t('settings.appearance')}>
  <SettingRow id="theme" wide title={t('settings.theme.label')} fact={t('settings.theme.fact')}>
    {#snippet control()}
      <Segmented options={themeOptions} value={theme.preference} label={t('settings.theme.label')} onchange={chooseTheme} />
    {/snippet}
  </SettingRow>
  <SettingRow id="language" wide title={t('settings.language.label')} fact={t('settings.language.fact')}>
    {#snippet control()}
      <Segmented
        options={languageOptions}
        value={data.prefs.locale}
        label={t('settings.language.label')}
        onchange={(v) => void data.setPrefs({ locale: v })}
      />
    {/snippet}
  </SettingRow>
</Group>

<Group title={t('settings.lessons')}>
  <SettingRow id="grid" title={t('settings.grid.label')} fact={t('settings.grid.fact')}>
    {#snippet control()}
      <Switch checked={prefs.grid} label={t('settings.grid.label')} hideLabel onchange={(on) => prefs.setGrid(on)} />
    {/snippet}
  </SettingRow>
  <SettingRow id="mode" title={t('settings.mode.label')} fact={t('settings.mode.fact')}>
    {#snippet control()}
      <Segmented options={modeOptions} value={prefs.mode} label={t('settings.mode.label')} onchange={(v) => prefs.setMode(v)} />
    {/snippet}
  </SettingRow>
</Group>

<Group title={t('settings.shortcuts')} keyboardOnly testid="shortcuts">
  <dl data-setting="shortcuts">
    {#each shortcuts as s (s.label)}
      <div class="item">
        <dt>{s.label}</dt>
        <dd><Kbd keys={s.keys} /></dd>
      </div>
    {/each}
  </dl>
</Group>

<style>
  dl {
    margin: 0;
  }

  .item {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-4);
    min-height: 40px;
    padding: var(--space-2) var(--space-4);
  }

  .item + .item {
    border-top: var(--border) solid var(--line);
  }

  dt {
    min-width: 0;
    color: var(--text);
    font-size: var(--text-small);
    overflow-wrap: anywhere;
  }

  dd {
    flex: none;
    margin: 0;
  }
</style>
