<script lang="ts">
  import { ICONS, ICON_FILLS, type IconName } from './icons';

  let { name, size = 18, filled = false }: { name: IconName; size?: number; filled?: boolean } = $props();
</script>

<svg
  width={size}
  height={size}
  viewBox="0 0 24 24"
  fill={filled ? 'currentColor' : 'none'}
  stroke="currentColor"
  stroke-width="1.75"
  stroke-linecap="round"
  stroke-linejoin="round"
  aria-hidden="true"
>
  {#if ICONS[name]}<path d={ICONS[name]} />{/if}
  {#if ICON_FILLS[name]}<path d={ICON_FILLS[name]} fill="currentColor" stroke="none" />{/if}
</svg>
