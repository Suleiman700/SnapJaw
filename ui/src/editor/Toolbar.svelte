<script lang="ts">
  import Icon from '../lib/Icon.svelte';
  import { t, type StringKey } from '../lib/i18n';
  import type { EditorAction } from './api';
  import { TOOLS, type Tool } from './model/types';

  let {
    tool,
    busy,
    canUndo,
    canRedo,
    panelOpen,
    onTool,
    onUndo,
    onRedo,
    onAction,
    onTogglePanel,
  }: {
    tool: Tool;
    busy: boolean;
    canUndo: boolean;
    canRedo: boolean;
    panelOpen: boolean;
    onTool: (tool: Tool) => void;
    onUndo: () => void;
    onRedo: () => void;
    onAction: (action: EditorAction) => void;
    onTogglePanel: () => void;
  } = $props();

  const toolLabel = (x: Tool) => t(`editor.tool.${x}` as StringKey);
</script>

<header class="toolbar">
  <div class="group" role="toolbar" aria-label={t('editor.tools')}>
    {#each TOOLS as x (x)}
      <button class="icon ghost" aria-pressed={tool === x} title={toolLabel(x)} aria-label={toolLabel(x)} onclick={() => onTool(x)}>
        <Icon name={x} />
      </button>
    {/each}
  </div>
  <div class="group">
    <button class="icon ghost" title={t('editor.undo')} aria-label={t('editor.undo')} disabled={!canUndo} onclick={onUndo}>
      <Icon name="undo" />
    </button>
    <button class="icon ghost" title={t('editor.redo')} aria-label={t('editor.redo')} disabled={!canRedo} onclick={onRedo}>
      <Icon name="redo" />
    </button>
  </div>
  <div class="group actions">
    <button class="primary" disabled={busy} onclick={() => onAction('copy')}>
      <Icon name="copy" size={16} />{t('editor.copy')}
    </button>
    <button disabled={busy} onclick={() => onAction('save')}>
      <Icon name="save" size={16} />{t('editor.save')}
    </button>
    <button class="icon" title={t('editor.saveAs')} aria-label={t('editor.saveAs')} disabled={busy} onclick={() => onAction('saveAs')}>
      <Icon name="saveAs" />
    </button>
    <button class="icon" title={t('editor.pin')} aria-label={t('editor.pin')} disabled={busy} onclick={() => onAction('pin')}>
      <Icon name="pin" />
    </button>
    <button class="icon" title={t('editor.reveal')} aria-label={t('editor.reveal')} disabled={busy} onclick={() => onAction('reveal')}>
      <Icon name="folder" />
    </button>
    <button class="icon" title={t('editor.delete')} aria-label={t('editor.delete')} disabled={busy} onclick={() => onAction('delete')}>
      <Icon name="trash" />
    </button>
    <button class="icon ghost" title={t('editor.togglePanel')} aria-label={t('editor.togglePanel')} aria-pressed={panelOpen} onclick={onTogglePanel}>
      <Icon name="panel" />
    </button>
  </div>
</header>

<style>
  .toolbar {
    grid-column: 1 / -1;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 12px;
    padding-block: 6px;
    padding-inline: 8px;
    background: var(--surface);
    border-block-end: 1px solid var(--border);
  }

  .group {
    display: flex;
    align-items: center;
    gap: 2px;
  }

  .actions {
    gap: 6px;
    margin-inline-start: auto;
  }
</style>
