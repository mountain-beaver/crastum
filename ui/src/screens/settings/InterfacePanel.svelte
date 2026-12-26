<script lang="ts">
  // Appearance & Language: theme, colours of meaning and language, how lessons behave, and the keyboard.
  import { data } from '../../lib/data/app.svelte'
  import { demoStorage } from '../../lib/demo/storage'
  import { LANGUAGES, t, type Locale } from '../../lib/i18n'
  import { theme, type ThemePreference } from '../../lib/theme/theme.svelte'
  import { Kbd, NativeSelect, Segmented, Switch, toast } from '../../lib/ui'
  import { SHORTCUTS } from '../../shell/shortcuts'
  import Group from './Group.svelte'
  import { prefs, type LessonMode } from './prefs.svelte'
  import SettingRow from './SettingRow.svelte'
  import { storage } from './storage.svelte'

  const themeOptions: { value: ThemePreference; label: string }[] = $derived([
    { value: 'auto', label: t('settings.theme.auto') },
    { value: 'dark', label: t('settings.theme.dark') },
    { value: 'light', label: t('settings.theme.light') },
  ])
  const languageOptions: { value: Locale; label: string }[] = $derived([
    { value: 'auto', label: t('settings.language.auto') },
    // Each in its own words: whoever cannot read the interface still finds theirs.
    ...LANGUAGES.map((l) => ({ value: l.code, label: l.name })),
  ])
  const modeOptions: { value: LessonMode; label: string }[] = $derived([
    { value: 'guided', label: t('settings.mode.guided') },
    { value: 'solo', label: t('settings.mode.solo') },
  ])
  const shortcuts: { label: string; keys: string[] }[] = $derived(SHORTCUTS.map((s) => ({ label: t(s.label), keys: [...s.keys] })))

  function chooseTheme(v: ThemePreference) {
    const before = demoStorage.get('theme')
    if (!theme.set(v)) toast.show(t('settings.theme.notSaved'), { tone: 'alert' })
    else storage.noteTheme(v, before)
    // The learner's preferences in the store follow (a restore or another device reads them there).
    void data.setPrefs({ theme: v })
  }

  async function chooseLanguage(value: string, select: HTMLSelectElement) {
    // The refusal is shown by setPrefs; the list goes back to what is stored.
    if (!(await data.setPrefs({ locale: value as Locale }))) select.value = data.prefs.locale
  }

  function chooseMeaning(on: boolean) {
    if (!prefs.setMeaningColours(on)) toast.show(t('settings.meaning.notSaved'), { tone: 'alert' })
  }
</script>

<Group title={t('settings.language.label')}>
  <SettingRow id="language" wide title={t('settings.language.interface')} fact={t('settings.language.fact')}>
    {#snippet control()}
      <NativeSelect testid="language" options={languageOptions} value={data.prefs.locale} label={t('settings.language.label')} onchange={chooseLanguage} />
    {/snippet}
  </SettingRow>
</Group>

<Group title={t('settings.appearance')}>
  <SettingRow id="theme" wide title={t('settings.theme.label')} fact={t('settings.theme.fact')}>
    {#snippet control()}
      <Segmented options={themeOptions} value={theme.preference} label={t('settings.theme.label')} onchange={chooseTheme} />
    {/snippet}
  </SettingRow>
  <SettingRow id="meaning" title={t('settings.meaning.label')} fact={t('settings.meaning.fact')}>
    {#snippet control()}
      <Switch checked={prefs.meaningColours} label={t('settings.meaning.label')} hideLabel onchange={chooseMeaning} />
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
  :global([data-setting='language'] select) {
    min-width: 200px;
    max-width: 100%;
    min-height: var(--control-h);
    padding: 0 var(--space-3);
    border: var(--border) solid var(--control-border);
    border-radius: var(--radius-md);
    background: var(--bg);
    color: var(--text-strong);
    font-size: var(--text-small);
  }

  @media (pointer: coarse), (max-width: 649px) {
    :global([data-setting='language'] select) {
      width: 100%;
      min-height: var(--hit);
      font-size: 16px;
    }
  }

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
