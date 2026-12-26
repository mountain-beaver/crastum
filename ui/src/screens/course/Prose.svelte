<script lang="ts">
  // The text of a part: Markdown through the one sanctioned renderer, set for reading. The three
  // colours of meaning also live in the model, so each of them always has a partner.
  import RichText from '../../lib/ui/RichText.svelte'

  let { text }: { text: string } = $props()
</script>

<div class="prose"><RichText {text} testid="course-text" partners={[1, 1, 2, 2, 3, 3]} /></div>

<style>
  .prose :global(.rich) {
    color: var(--text);
    font-size: 17px;
    line-height: 1.6;
    text-wrap: pretty;
  }

  .prose :global(.rich > * + *) {
    margin-top: 0.85em;
  }

  .prose :global(.katex-display) {
    margin-block: 1.1em;
    font-size: 1.12em;
    overflow-x: auto;
    overflow-y: hidden;
  }

  @media (max-width: 1099px) {
    .prose :global(.rich) {
      font-size: 16px;
    }
  }
</style>
