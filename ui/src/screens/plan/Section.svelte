<script lang="ts">
  // A titled block of a secondary screen: h2, optional meta text and action, then the content.
  // Shared by the plan and practice screens.
  import type { Snippet } from 'svelte'

  interface Props {
    title: string
    /** Quiet text beside the title ("30 min"). */
    meta?: string
    /** One quiet line under the heading. */
    lead?: string
    actions?: Snippet
    /** The content is a list of rows: a rule above the first one. */
    list?: boolean
    children: Snippet
  }

  let { title, meta, lead, actions, list = false, children }: Props = $props()
  const uid = $props.id()
</script>

<section class="section" aria-labelledby="{uid}-title">
  <header class="head">
    <h2 id="{uid}-title">{title}</h2>
    {#if meta}<span class="meta">{meta}</span>{/if}
    {#if actions}<div class="actions">{@render actions()}</div>{/if}
  </header>
  {#if lead}<p class="lead">{lead}</p>{/if}
  {#if list}
    <div class="rows">{@render children()}</div>
  {:else}
    {@render children()}
  {/if}
</section>

<style>
  .section {
    margin-bottom: var(--space-8);
  }

  .head {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: var(--space-1) var(--space-3);
    min-height: var(--control-h);
    margin-bottom: var(--space-2);
  }

  h2 {
    flex: 1 0 auto;
    font-size: var(--text-h2);
    font-weight: var(--weight-semibold);
    letter-spacing: var(--tracking-h2);
  }

  .meta {
    color: var(--text-muted);
    font-size: var(--text-nav);
  }

  .actions {
    display: flex;
    gap: var(--space-2);
  }

  .lead {
    margin-bottom: var(--space-3);
    color: var(--text-muted);
    font-size: var(--text-small);
  }

  .rows {
    border-top: var(--border) solid var(--line);
  }
</style>
