<script lang="ts">
  // Skill details (D-53, D11): a right-side sheet on desktop, a bottom sheet on phones, with
  // titled sections instead of a wall of identical bold labels. The text is Atlas content from
  // the skill registry, rendered as plain text. The instruction is the learner's to edit on the
  // desktop (`tutor_instruction_set`, Reset returns to the shipped text); the card's check, the
  // output contract and the untrusted-data rule are locked: shown, never editable.
  import { reasonOf } from '../../lib/bridge/tutor'
  import { skillKind, type Skill } from '../../lib/demo'
  import { data } from '../../lib/data/app.svelte'
  import { tutor } from '../../lib/data/tutor.svelte'
  import { reasonLine } from '../../lib/data/tutor-text'
  import { t } from '../../lib/i18n'
  import { Button, Icon, Sheet, Switch, Tag, toast } from '../../lib/ui'
  import { skillPrefs } from './prefs.svelte'

  interface Props {
    open: boolean
    skill: Skill
  }

  let { open = $bindable(), skill }: Props = $props()

  const kind = $derived(skillKind(skill))
  const tone = $derived(kind === 'active' ? 'current' : kind === 'required' ? 'warning' : 'neutral')
  const status = $derived(
    kind === 'active'
      ? t('skills.sheet.statusActive')
      : kind === 'required'
        ? t('skills.sheet.statusRequired')
        : t('skills.sheet.statusPreference'),
  )
  const steps = (text: string) => text.split(/(?<=[.!?])\s+/).filter(Boolean)

  /** What the tutor knows about this skill (instruction in use, payload keys), when it is read. */
  const info = $derived(tutor.skills.find((x) => x.id === skill.id))
  const editable = $derived(data.host === 'native' && !!info)
  const instruction = $derived(info?.instruction ?? skill.instruction)
  let text = $state('')
  let error = $state('')
  let busy = $state(false)
  // The field starts from the instruction in use whenever another skill opens or it changes.
  $effect(() => {
    text = instruction
    error = ''
  })

  async function save(value: string | null) {
    const port = tutor.port
    if (!port || busy) return
    busy = true
    error = ''
    try {
      const next = await port.instructionSet({ skill: skill.id, text: value })
      tutor.skills = tutor.skills.map((x) => (x.id === next.id ? next : x))
      text = next.instruction
      toast.show(t(value === null ? 'skills.sheet.instructionReset' : 'skills.sheet.instructionSaved'))
    } catch (e) {
      error = reasonLine(reasonOf(e))
    } finally {
      busy = false
    }
  }
</script>

{#snippet locked(what: string)}
  <span class="badge"><Icon name="lock" />{t('skills.sheet.locked')}</span><span class="sr-only">{what}</span>
{/snippet}

<Sheet bind:open title={skill.name} description={skill.purpose}>
  <div class="status" data-testid="skill-status">
    <div class="state">
      <Tag {tone}>{t(`skills.kind.${kind}`)}</Tag>
      {#if kind === 'preference'}
        <Switch
          checked={skillPrefs.enabled(skill.id)}
          label={t('skills.use', { name: skill.name })}
          hideLabel
          testid="skill-sheet-switch"
          skill={skill.id}
          onchange={(on) => skillPrefs.set(skill.id, on)}
        />
      {/if}
    </div>
    <p>{status}</p>
  </div>

  <section>
    <h3>{t('skills.sheet.when')}</h3>
    <p>{skill.trigger}</p>
  </section>
  <section>
    <h3>{t('skills.sheet.inputs')}</h3>
    <p>{skill.input}</p>
  </section>
  <section>
    <h3>{t('skills.sheet.instructions')}</h3>
    {#if editable}
      <label class="sr-only" for="skill-instruction-{skill.id}">{t('skills.sheet.instructionLabel', { name: skill.name })}</label>
      <textarea
        id="skill-instruction-{skill.id}"
        class="instruction"
        rows="6"
        maxlength="2000"
        data-testid="skill-instruction"
        bind:value={text}
        oninput={() => (error = '')}
      ></textarea>
      <p class="hint">{info?.overridden ? t('skills.sheet.instructionEdited') : t('skills.sheet.instructionShipped')}</p>
      {#if error}<p class="error" role="alert" data-testid="skill-instruction-error">{error}</p>{/if}
      <div class="actions">
        <Button size="sm" disabled={busy || !info?.overridden} data-testid="skill-instruction-reset" onclick={() => void save(null)}>{t('skills.sheet.instructionResetAction')}</Button>
        <Button size="sm" variant="primary" disabled={busy || text.trim() === '' || text === instruction} data-testid="skill-instruction-save" onclick={() => void save(text)}>{t('skills.sheet.instructionSave')}</Button>
      </div>
    {:else}
      <ol>
        {#each steps(instruction) as step (step)}<li>{step}</li>{/each}
      </ol>
      {#if data.host === 'web'}<p class="hint" data-testid="skill-instruction-web-note">{t('skills.sheet.instructionWeb')}</p>{/if}
    {/if}
  </section>
  <section>
    <h3>{t('skills.sheet.example')}</h3>
    <p>{skill.example}</p>
  </section>
  <section>
    <h3>{t('skills.sheet.sample')}</h3>
    <p class="sample">{skill.sample_output}</p>
  </section>
  <section>
    <h3>{t('skills.sheet.check')}</h3>
    <div class="locked" data-testid="skill-locked" data-what="check">
      {@render locked(t('skills.sheet.check'))}
      <ul>
        {#each steps(info?.check ?? skill.check) as step (step)}<li>{step}</li>{/each}
      </ul>
    </div>
  </section>
  <section>
    <h3>{t('skills.sheet.returns')}</h3>
    <div class="locked" data-testid="skill-locked" data-what="output">
      {@render locked(t('skills.sheet.returns'))}
      <p><code>{info?.output ?? skill.output}</code></p>
      {#if info?.payload_keys.length}
        <p class="keys">{t('skills.sheet.payloadKeys')} <code>{info.payload_keys.join(', ')}</code></p>
      {/if}
    </div>
  </section>
  <section>
    <h3>{t('skills.sheet.untrusted')}</h3>
    <div class="locked" data-testid="skill-locked" data-what="untrusted">
      {@render locked(t('skills.sheet.untrusted'))}
      <p>{t('skills.sheet.untrustedRule')}</p>
    </div>
  </section>
</Sheet>

<style>
  .status {
    margin-bottom: var(--space-2);
    padding: var(--space-3);
    border: var(--border) solid var(--line);
    border-radius: var(--radius-md);
    background: var(--surface);
  }

  .state {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
    margin-bottom: var(--space-1);
  }

  .status p {
    color: var(--text-muted);
    font-size: var(--text-meta);
  }

  section {
    padding: var(--space-4) 0;
    border-bottom: var(--border) solid var(--line);
  }

  section:last-child {
    border-bottom: 0;
    padding-bottom: 0;
  }

  h3 {
    margin-bottom: var(--space-1);
    color: var(--text-muted);
    font-size: var(--text-meta);
    font-weight: var(--weight-medium);
  }

  p,
  li {
    color: var(--text);
    font-size: var(--text-small);
    line-height: 1.5;
    overflow-wrap: anywhere;
  }

  ol,
  ul {
    display: grid;
    gap: var(--space-1);
    padding-left: var(--space-5);
  }

  ol {
    list-style: decimal;
  }

  ul {
    list-style: disc;
  }

  li::marker {
    color: var(--text-muted);
  }

  .sample {
    padding: var(--space-3);
    border-radius: var(--radius-md);
    background: var(--surface-sunken);
    font-family: var(--font-mono);
    font-size: var(--text-meta);
  }

  code {
    font-family: var(--font-mono);
    font-size: var(--text-meta);
  }

  /* Locked validators: shown with a lock and "Locked", never editable. */
  .locked {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  .badge {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    align-self: flex-start;
    color: var(--text-muted);
    font-size: var(--text-meta);
    font-weight: var(--weight-medium);
  }

  .badge :global(.icon) {
    width: var(--icon-sm);
    height: var(--icon-sm);
  }

  .keys {
    color: var(--text-muted);
    font-size: var(--text-meta);
  }

  .instruction {
    width: 100%;
    padding: var(--space-3);
    border: var(--border) solid var(--control-border);
    border-radius: var(--radius-md);
    background: var(--bg);
    color: var(--text);
    font-size: var(--text-small);
    line-height: 1.5;
    resize: vertical;
  }

  .hint {
    margin-top: var(--space-1);
    color: var(--text-muted);
    font-size: var(--text-meta);
  }

  .error {
    margin-top: var(--space-1);
    color: var(--danger);
  }

  .actions {
    display: flex;
    justify-content: flex-end;
    gap: var(--space-2);
    margin-top: var(--space-2);
  }

  @media (pointer: coarse) {
    .instruction {
      font-size: 16px;
    }
  }
</style>
