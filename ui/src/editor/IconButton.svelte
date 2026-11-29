<script lang="ts">
  import Icon from '../lib/Icon.svelte';
  import type { IconName } from '../lib/icons';
  import { tooltip } from '../lib/tooltip';

  let {
    icon,
    label,
    keys,
    pressed,
    disabled = false,
    tip = 'below',
    role,
    soft = false,
    onclick,
  }: {
    icon: IconName;
    label: string;
    /** Shortcut shown in the tooltip, e.g. "A" or "⌘Z". */
    keys?: string;
    /** Set for toggles and tools; leave undefined for plain actions. */
    pressed?: boolean;
    disabled?: boolean;
    /** Preferred tooltip side (it flips and stays inside the window). */
    tip?: 'below' | 'above';
    role?: 'radio';
    /** Quieter pressed state, for view toggles next to tools. */
    soft?: boolean;
    onclick: () => void;
  } = $props();
</script>

<button
  class="ib"
  class:soft
  type="button"
  {role}
  aria-label={label}
  aria-keyshortcuts={keys}
  aria-pressed={role ? undefined : pressed}
  aria-checked={role ? pressed : undefined}
  {disabled}
  {onclick}
  use:tooltip={{ label, keys, side: tip }}
>
  <Icon name={icon} />
</button>

<style>
  .ib {
    position: relative;
    inline-size: 32px;
    min-inline-size: 32px;
    block-size: 32px;
    min-block-size: 32px;
    padding: 0;
    border: none;
    border-radius: 8px;
    background: transparent;
    color: var(--text);
    transition:
      background-color 120ms ease,
      color 120ms ease;
  }

  .ib:hover:not(:disabled) {
    background: var(--surface-2);
  }

  .ib:active:not(:disabled) {
    background: var(--surface-3);
  }

  .ib[aria-pressed='true'],
  .ib[aria-checked='true'] {
    background: var(--accent);
    color: var(--accent-text);
    box-shadow: 0 1px 2px rgb(0 0 0 / 0.2);
  }

  .ib[aria-pressed='true']:hover:not(:disabled),
  .ib[aria-checked='true']:hover:not(:disabled) {
    background: var(--accent);
    filter: brightness(1.06);
  }

  .ib.soft[aria-pressed='true'] {
    background: var(--accent-soft);
    color: var(--accent);
    box-shadow: none;
  }

  .ib.soft[aria-pressed='true']:hover:not(:disabled) {
    background: var(--accent-soft);
  }

  @media (prefers-reduced-motion: reduce) {
    .ib {
      transition: none;
    }
  }
</style>
