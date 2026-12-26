<script lang="ts">
  // The quiet menu of a task: "Something is wrong here", then why. A reason takes the task out of
  // the review; the toast puts it back.
  import type { WithdrawReason } from '../../lib/bridge/places'
  import { t } from '../../lib/i18n'
  import { IconButton } from '../../lib/ui'
  import Menu from '../../lib/ui/Menu.svelte'
  import { createWithdraw } from './review.svelte'

  interface Props {
    pack_id: string
    task_id: string
    onwithdrawn: () => void
  }

  let { pack_id, task_id, onwithdrawn }: Props = $props()

  const REASONS: readonly WithdrawReason[] = ['answer', 'unclear', 'off_topic']

  let anchor: HTMLButtonElement | undefined = $state()
  let step = $state<'closed' | 'root' | 'why'>('closed')
  let focus = $state<'first' | 'last'>('first')

  function close(returnFocus: boolean) {
    step = 'closed'
    if (returnFocus) anchor?.focus()
  }

  function open(at: 'first' | 'last') {
    focus = at
    step = 'root'
  }

  function onbuttonkey(e: KeyboardEvent) {
    if (e.key !== 'ArrowDown' && e.key !== 'ArrowUp') return
    e.preventDefault()
    open(e.key === 'ArrowUp' ? 'last' : 'first')
  }

  const withdraw = createWithdraw(
    () => ({ pack_id, task_id }),
    () => onwithdrawn(),
  )

  function choose(reason: WithdrawReason) {
    close(true)
    void withdraw(reason)
  }
</script>

<span class="task-menu">
  <IconButton
    bind:element={anchor}
    icon="ellipsis"
    size="sm"
    label={t('practice.task.menu')}
    aria-haspopup="menu"
    aria-expanded={step !== 'closed'}
    data-testid="task-menu"
    onclick={() => (step === 'closed' ? open('first') : close(false))}
    onkeydown={onbuttonkey}
  />
  {#if step === 'root' && anchor}
    <Menu {anchor} {focus} label={t('practice.task.menu')} onclose={close} items={[{ id: 'task-wrong', label: t('practice.task.wrong'), run: () => (step = 'why') }]} />
  {:else if step === 'why' && anchor}
    <Menu
      {anchor}
      asks
      label={t('practice.task.why')}
      onclose={close}
      items={REASONS.map((reason) => ({ id: `task-reason-${reason}`, label: t(`practice.task.why.${reason}`), run: () => choose(reason) }))}
    />
  {/if}
</span>

<style>
  .task-menu {
    display: inline-flex;
  }
</style>
