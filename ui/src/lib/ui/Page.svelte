<script lang="ts">
  // Frame of a secondary screen (plan, practice, lab, library, skills, settings): centred column
  // up to 910 px, heading, one line of context, optional actions, then the content.
  import type { Snippet } from 'svelte'
  import PageHeading from './PageHeading.svelte'

  interface Props {
    title: string
    subtitle?: string
    /** Buttons beside the heading (Edit plan, Import text). */
    actions?: Snippet
    children: Snippet
  }

  let { title, subtitle, actions, children }: Props = $props()
</script>

<div class="page" data-flip>
  <div class="head">
    <div class="titles">
      <PageHeading text={title} class="page-title" />
      {#if subtitle}<p class="subtitle">{subtitle}</p>{/if}
    </div>
    {#if actions}<div class="actions">{@render actions()}</div>{/if}
  </div>
  {@render children()}
</div>

<style>
  .page {
    width: min(var(--page-max), 100% - 2 * var(--page-gutter));
    margin: 0 auto;
    padding: clamp(24px, 5vh, 56px) 0 64px;
  }

  .head {
    display: flex;
    align-items: flex-start;
    gap: var(--space-4);
    margin-bottom: var(--space-6);
  }

  .titles {
    flex: 1;
    min-width: 0;
  }

  .titles :global(.page-title) {
    font-size: var(--text-heading);
    font-weight: var(--weight-semibold);
    line-height: var(--leading-tight);
    letter-spacing: var(--tracking-heading);
  }

  .subtitle {
    margin-top: var(--space-1);
    color: var(--text-muted);
    font-size: var(--text-small);
  }

  .actions {
    display: flex;
    flex: none;
    gap: var(--space-2);
  }

  @media (max-width: 649px) {
    .titles :global(.page-title) {
      font-size: 24px;
    }
  }

  /* Landscape phones: the page head must not eat the screen (M2). After the narrow rule, so a
     640 px wide landscape phone gets the compact title too. */
  @media (max-height: 480px) {
    .page {
      padding-top: var(--space-4);
    }

    .head {
      margin-bottom: var(--space-3);
    }

    .titles :global(.page-title) {
      font-size: var(--text-h2);
    }
  }
</style>
