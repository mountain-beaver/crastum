<script lang="ts">
  // Toast region, mounted once by the shell inside the main column: bottom centre, above the
  // lesson footer, never over the sidebar or header (D6, I14). Both live regions stay mounted
  // so screen readers announce the full text when it appears (E8).
  import { t } from '../i18n'
  import Icon from '../icons/Icon.svelte'
  import Button from './Button.svelte'
  import IconButton from './IconButton.svelte'
  import { toast, type ToastItem } from './toast.svelte'

  // Snippet arguments follow toast.status: once a toast is gone, a late focusout or pointerleave
  // of its leaving element sees null. Such an event has nothing left to release.
  const idOf = (it: ToastItem | null): number => it?.id ?? -1
</script>

{#snippet item(it: ToastItem)}
  <!-- The status toast waits while the pointer rests on it or focus is inside.
       The pointer handlers only pause a timer; the toast's controls are its buttons. -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class="toast {it.tone}"
    data-testid="toast"
    data-id={it.id}
    onpointerenter={(e) => e.pointerType === 'mouse' && toast.hold(idOf(it), 'hover')}
    onpointerleave={(e) => e.pointerType === 'mouse' && toast.release(idOf(it), 'hover')}
    onfocusin={() => toast.hold(idOf(it), 'focus')}
    onfocusout={(e) => {
      if (!(e.currentTarget as HTMLElement).contains(e.relatedTarget as Node | null)) toast.release(idOf(it), 'focus')
    }}
  >
    <Icon name={it.tone === 'alert' ? 'circle-alert' : 'circle-check'} />
    <span class="text">{it.text}</span>
    {#if it.action}
      <Button
        variant="ghost"
        size="sm"
        onclick={() => {
          // `it` follows toast.status (snippet arguments are lazy): read the id before the action
          // runs, or a toast shown by the action itself would be dismissed with this one.
          const id = it.id
          it.action?.run()
          toast.dismiss(id)
        }}>{it.action.label}</Button
      >
    {/if}
    <IconButton icon="x" size="sm" label={t('common.toast.dismiss')} tip={false} onclick={() => toast.dismiss(it.id)} />
  </div>
{/snippet}

<section class="toaster" data-testid="toasts" aria-label={t('common.toast.region')}>
  <div role="status" aria-live="polite" aria-atomic="true">
    {#if toast.status}{#key toast.status.id}{@render item(toast.status)}{/key}{/if}
  </div>
  <div role="alert" aria-atomic="true">
    {#if toast.kept}{#key toast.kept.id}{@render item(toast.kept)}{/key}{/if}
    {#if toast.alert}{#key toast.alert.id}{@render item(toast.alert)}{/key}{/if}
  </div>
</section>

<style>
  .toaster {
    position: absolute;
    left: 50%;
    bottom: var(--toast-offset, var(--space-5));
    z-index: var(--z-toast);
    display: flex;
    flex-direction: column-reverse;
    align-items: center;
    gap: var(--space-2);
    width: min(440px, calc(100% - 2 * var(--page-gutter)));
    transform: translateX(-50%);
    pointer-events: none;
  }

  .toaster > div {
    display: contents;
  }

  .toast {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    width: fit-content;
    max-width: 100%;
    min-height: 40px;
    padding: 4px 4px 4px 12px;
    border: var(--border) solid var(--line);
    border-radius: var(--radius-2xl);
    background: var(--surface);
    box-shadow: var(--shadow-1);
    color: var(--text);
    font-size: var(--text-nav);
    pointer-events: auto;
    animation: toast-in var(--dur-base) var(--ease-out) both;
  }

  .toast > :global(.icon) {
    color: var(--success);
  }

  .toast.alert > :global(.icon) {
    color: var(--danger);
  }

  .text {
    flex: 1;
    min-width: 0;
  }

  @keyframes toast-in {
    from {
      opacity: 0;
      transform: translateY(8px);
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .toast {
      animation-name: toast-fade;
      animation-duration: var(--fade-base);
    }

    @keyframes toast-fade {
      from {
        opacity: 0;
      }
    }
  }
</style>
