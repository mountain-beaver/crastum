<script lang="ts">
  // Advanced: screens that left the main navigation (D-105) and stay one click away from here,
  // and the test of a failing save, which is for the curious.
  import { t } from '../../lib/i18n'
  import { router } from '../../lib/router/router.svelte'
  import { Button, Row } from '../../lib/ui'
  import Group from './Group.svelte'
  import SettingRow from './SettingRow.svelte'
  import { storage } from './storage.svelte'
</script>

<Group title={t('settings.advanced.content')} testid="settings-advanced">
  <div data-setting="skills">
    <Row icon="wand-sparkles" title={t('settings.advanced.skills')} fact={t('settings.advanced.skillsFact')} onclick={() => router.go('skills')} />
  </div>
  <div data-setting="library">
    <Row icon="library" title={t('settings.advanced.library')} fact={t('settings.advanced.libraryFact')} onclick={() => router.go('library')} />
  </div>
</Group>

<Group title={t('settings.diagnostics')}>
  <SettingRow id="save-test" title={t('settings.diagnostics.test')} fact={t('settings.diagnostics.testFact')}>
    {#snippet control()}
      <!-- One button for both states, so keyboard focus stays on it (E8). -->
      <Button onclick={() => (storage.simulating ? storage.retry() : storage.simulateFailure())}>
        {storage.simulating ? t('settings.data.retry') : t('settings.diagnostics.simulate')}
      </Button>
    {/snippet}
  </SettingRow>
</Group>
