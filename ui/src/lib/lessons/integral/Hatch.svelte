<script lang="ts">
  // The filling of an area that counts as minus: stripes, so it differs without a second colour.
  let { id }: { id: string } = $props()
</script>

<defs>
  <pattern {id} width="8" height="8" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">
    <path d="M2 0V8" />
  </pattern>
</defs>

<style>
  path {
    fill: none;
    stroke: var(--link-3);
    stroke-width: 3;
  }
</style>
