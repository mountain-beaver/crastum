<script lang="ts">
  // The brand mark, decorative: the name stands next to it. It takes the colour of the text around it.
  import { BRAND_MARK_PATH, BRAND_MARK_VIEWBOX } from '../icons/brand-mark'

  let { size = 18 }: { size?: number } = $props()
</script>

<svg class="brand-mark" width={size} height={size} viewBox={BRAND_MARK_VIEWBOX} aria-hidden="true">
  <path d={BRAND_MARK_PATH} />
</svg>

<style>
  .brand-mark {
    flex: none;
    fill: currentColor;
  }
</style>
