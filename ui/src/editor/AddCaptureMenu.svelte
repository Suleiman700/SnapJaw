<script lang="ts">
  import { t } from '../lib/i18n';
  import type { AddMode } from './api';
  import IconButton from './IconButton.svelte';

  let {
    open,
    disabled,
    keys,
    onToggle,
    onPick,
  }: {
    open: boolean;
    disabled: boolean;
    /** Shortcut for a region capture, shown in the tooltip and next to Region. */
    keys: string;
    onToggle: () => void;
    onPick: (mode: AddMode) => void;
  } = $props();

  const MODES: { mode: AddMode; label: 'editor.add.region' | 'editor.add.window' | 'editor.add.screen' | 'editor.add.allScreens' }[] = [
    { mode: 'region', label: 'editor.add.region' },
    { mode: 'window', label: 'editor.add.window' },
    { mode: 'screen', label: 'editor.add.screen' },
    { mode: 'allScreens', label: 'editor.add.allScreens' },
  ];
</script>

<div class="add">
  <IconButton icon="addCapture" label={t('editor.add')} {keys} pressed={open} soft {disabled} onclick={onToggle} />
  {#if open}
    <div class="pop" role="menu" aria-label={t('editor.add')}>
      <p class="hint">{t('editor.add.hint')}</p>
      {#each MODES as m (m.mode)}
        <button class="item" type="button" role="menuitem" onclick={() => onPick(m.mode)}>
          <span>{t(m.label)}</span>
          {#if m.mode === 'region'}<kbd>{keys}</kbd>{/if}
        </button>
      {/each}
    </div>
  {/if}
</div>

<style>
  .add {
    position: relative;
  }

  .pop {
    position: absolute;
    inset-block-start: calc(100% + 8px);
    inset-inline-start: 0;
    z-index: 30;
    display: flex;
    flex-direction: column;
    gap: 2px;
    inline-size: 220px;
    padding: 6px;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--surface);
    box-shadow: var(--shadow);
    color: var(--text);
  }

  .hint {
    padding-block: 4px 6px;
    padding-inline: 8px;
    color: var(--text-muted);
    font-size: 12px;
  }

  .item {
    justify-content: space-between;
    min-block-size: 30px;
    padding-inline: 8px;
    border: none;
    border-radius: 6px;
    background: transparent;
    color: inherit;
    font-size: 13px;
    text-align: start;
  }

  .item:hover,
  .item:focus-visible {
    background: var(--surface-2);
  }

  kbd {
    padding-inline: 4px;
    border-radius: 3px;
    background: color-mix(in srgb, currentColor 12%, transparent);
    font-family: var(--mono);
    font-size: 11px;
    color: var(--text-muted);
  }
</style>
