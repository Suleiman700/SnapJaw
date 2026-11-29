<script lang="ts">
  import Icon from '../lib/Icon.svelte';
  import type { IconName } from '../lib/icons';

  let {
    icon,
    label,
    keys,
    pressed,
    disabled = false,
    tip = 'below',
    align = 'center',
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
    tip?: 'below' | 'above';
    /** Tooltip alignment, so tips at the window edges stay on screen. */
    align?: 'center' | 'start' | 'end';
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
>
  <Icon name={icon} />
  <span class="tip {tip} {align}" aria-hidden="true">{label}{#if keys}<kbd>{keys}</kbd>{/if}</span>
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

  .tip {
    position: absolute;
    z-index: 40;
    display: flex;
    align-items: center;
    gap: 8px;
    padding-block: 4px;
    padding-inline: 8px;
    border-radius: 6px;
    background: var(--tip-bg);
    color: var(--tip-text);
    font-size: 12px;
    font-weight: 500;
    line-height: 1.3;
    white-space: nowrap;
    pointer-events: none;
    opacity: 0;
    transition: opacity 100ms ease;
  }

  .below {
    inset-block-start: calc(100% + 8px);
  }

  .above {
    inset-block-end: calc(100% + 8px);
  }

  .center {
    inset-inline-start: 50%;
    translate: -50% 0;
  }

  :global([dir='rtl']) .center {
    translate: 50% 0;
  }

  .start {
    inset-inline-start: 0;
  }

  .end {
    inset-inline-end: 0;
  }

  .ib:hover .tip,
  .ib:focus-visible .tip {
    opacity: 1;
    transition-delay: 450ms;
  }

  kbd {
    padding-inline: 4px;
    border-radius: 3px;
    background: color-mix(in srgb, currentColor 16%, transparent);
    font-family: var(--mono);
    font-size: 11px;
  }

  @media (prefers-reduced-motion: reduce) {
    .ib,
    .tip {
      transition: none;
    }

    .ib:hover .tip,
    .ib:focus-visible .tip {
      transition-delay: 0ms;
    }
  }
</style>
