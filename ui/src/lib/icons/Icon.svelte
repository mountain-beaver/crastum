<script lang="ts">
  import { ICONS, type IconName, type IconShape } from './icons'

  interface Props {
    name: IconName
    /** Pixel size; defaults to the --icon token through CSS. */
    size?: number
    strokeWidth?: number
    class?: string
  }

  let { name, size, strokeWidth = 1.75, class: className = '' }: Props = $props()
  const shapes: IconShape[] = $derived(ICONS[name])
</script>

<svg
  class="icon {className}"
  viewBox="0 0 24 24"
  width={size}
  height={size}
  fill="none"
  stroke="currentColor"
  stroke-width={strokeWidth}
  stroke-linecap="round"
  stroke-linejoin="round"
  aria-hidden="true"
  focusable="false"
>
  {#each shapes as s, i (i)}
    {#if 'd' in s}
      <path d={s.d} />
    {:else if 'circle' in s}
      <circle cx={s.circle[0]} cy={s.circle[1]} r={s.circle[2]} />
    {:else}
      <rect x={s.rect[0]} y={s.rect[1]} width={s.rect[2]} height={s.rect[3]} rx={s.rect[4]} />
    {/if}
  {/each}
</svg>

<style>
  .icon {
    width: var(--icon);
    height: var(--icon);
  }

  .icon[width] {
    width: auto;
    height: auto;
  }
</style>
