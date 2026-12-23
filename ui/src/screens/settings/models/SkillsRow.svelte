<script lang="ts">
  // The way to the Skills screen (also in the web demo).
  import { t } from '../../../lib/i18n'
  import { router } from '../../../lib/router/router.svelte'
  import { Row } from '../../../lib/ui'
</script>

<Row icon="wand-sparkles" title={t('settings.models.manageSkills')} fact={t('settings.models.manageSkillsFact')} onclick={() => router.go('skills')} />
