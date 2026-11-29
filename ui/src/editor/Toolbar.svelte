<script lang="ts">
  import Icon from '../lib/Icon.svelte';
  import { t, type StringKey } from '../lib/i18n';
  import { tooltip } from '../lib/tooltip';
  import type { AddMode, EditorAction } from './api';
  import AddCaptureMenu from './AddCaptureMenu.svelte';
  import EffectsTool from './EffectsTool.svelte';
  import { TOOL_KEYS } from './model/keymap';
  import type { EffectMode, Tool } from './model/types';
  import IconButton from './IconButton.svelte';

  let {
    tool,
    busy,
    canUndo,
    canRedo,
    panelOpen,
    isMac,
    onTool,
    onUndo,
    onRedo,
    onAction,
    onTogglePanel,
    addOpen,
    onToggleAdd,
    onAdd,
    effect,
    effectsOpen,
    onToggleEffects,
    onEffect,
  }: {
    tool: Tool;
    busy: boolean;
    canUndo: boolean;
    canRedo: boolean;
    panelOpen: boolean;
    isMac: boolean;
    onTool: (tool: Tool) => void;
    onUndo: () => void;
    onRedo: () => void;
    onAction: (action: EditorAction) => void;
    onTogglePanel: () => void;
    addOpen: boolean;
    onToggleAdd: () => void;
    onAdd: (mode: AddMode) => void;
    /** The effects tool's current effect. */
    effect: EffectMode;
    effectsOpen: boolean;
    onToggleEffects: () => void;
    onEffect: (mode: EffectMode) => void;
  } = $props();

  // Tool families: pointer, shapes, freehand and labels, effects, frame and colour.
  const GROUPS: Tool[][] = [['select'], ['arrow', 'line', 'rect', 'ellipse'], ['pen', 'highlighter', 'text', 'step'], ['blur', 'spotlight'], ['crop', 'picker']];

  const keyOf = Object.fromEntries(Object.entries(TOOL_KEYS).map(([code, x]) => [x, code.replace(/^Key/, '')])) as Record<Tool, string>;
  const mod = (k: string) => (isMac ? `⌘${k}` : `Ctrl+${k}`);
  const shiftMod = (k: string) => (isMac ? `⇧⌘${k}` : `Ctrl+Shift+${k}`);
  const toolLabel = (x: Tool) => t(`editor.tool.${x}` as StringKey);
</script>

<header class="toolbar">
  <div class="tools" role="toolbar" aria-label={t('editor.tools')}>
    {#each GROUPS as group, g (g)}
      {#if g > 0}<span class="rule" aria-hidden="true"></span>{/if}
      {#each group as x (x)}
        {#if x === 'blur'}
          <EffectsTool
            mode={effect}
            active={tool === 'blur'}
            open={effectsOpen}
            keys={keyOf[x]}
            onSelect={() => onTool('blur')}
            onToggle={onToggleEffects}
            onPick={onEffect}
          />
        {:else}
          <IconButton icon={x} label={toolLabel(x)} keys={keyOf[x]} pressed={tool === x} onclick={() => onTool(x)} />
        {/if}
      {/each}
    {/each}
    <span class="rule" aria-hidden="true"></span>
    <IconButton icon="undo" label={t('editor.undo')} keys={mod('Z')} disabled={!canUndo} onclick={onUndo} />
    <IconButton icon="redo" label={t('editor.redo')} keys={isMac ? shiftMod('Z') : mod('Y')} disabled={!canRedo} onclick={onRedo} />
  </div>

  <div class="actions">
    <AddCaptureMenu open={addOpen} disabled={busy} keys={shiftMod('A')} onToggle={onToggleAdd} onPick={onAdd} />
    <span class="rule" aria-hidden="true"></span>
    <IconButton icon="pin" label={t('editor.pin')} disabled={busy} onclick={() => onAction('pin')} />
    <IconButton icon="folder" label={t('editor.reveal')} disabled={busy} onclick={() => onAction('reveal')} />
    <IconButton icon="trash" label={t('editor.delete')} disabled={busy} onclick={() => onAction('delete')} />
    <span class="rule" aria-hidden="true"></span>
    <IconButton icon="saveAs" label={t('editor.saveAs')} keys={shiftMod('S')} disabled={busy} onclick={() => onAction('saveAs')} />
    <IconButton icon="save" label={t('editor.save')} keys={mod('S')} disabled={busy} onclick={() => onAction('save')} />
    <button
      class="copy"
      type="button"
      disabled={busy}
      aria-keyshortcuts={mod('C')}
      onclick={() => onAction('copy')}
      use:tooltip={{ label: t('editor.copyTip') }}
    >
      <Icon name="copy" size={16} />
      <span>{t('editor.copy')}</span>
      <kbd>{mod('C')}</kbd>
    </button>
    <span class="rule" aria-hidden="true"></span>
    <IconButton icon="panel" label={t('editor.togglePanel')} pressed={panelOpen} soft onclick={onTogglePanel} />
  </div>
</header>

<style>
  .toolbar {
    position: relative;
    /* Above the style tray (.jaw, z-index 11) so toolbar menus such as the
       Effects and Add-capture dropdowns are never hidden behind it. */
    z-index: 12;
    grid-column: 1 / -1;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    min-block-size: 48px;
    padding-block: 6px;
    padding-inline: 8px;
    background: var(--surface);
    border-block-end: 1px solid var(--border);
    transition: background-color 160ms ease;
  }

  .tools,
  .actions {
    display: flex;
    align-items: center;
    gap: 2px;
  }

  .rule {
    inline-size: 1px;
    block-size: 20px;
    margin-inline: 6px;
    background: var(--border);
  }

  .copy {
    gap: 6px;
    min-block-size: 32px;
    margin-inline-start: 4px;
    padding-inline: 12px 8px;
    border: none;
    border-radius: 8px;
    background: var(--accent);
    color: var(--accent-text);
    font-weight: 600;
    box-shadow: 0 1px 2px rgb(0 0 0 / 0.2);
  }

  .copy:hover:not(:disabled) {
    background: var(--accent);
    filter: brightness(1.07);
  }

  .copy kbd {
    padding-inline: 5px;
    border-radius: 4px;
    background: rgb(255 255 255 / 0.18);
    font-family: var(--mono);
    font-size: 11px;
    font-weight: 500;
  }

  @media (prefers-reduced-motion: reduce) {
    .toolbar {
      transition: none;
    }
  }
</style>
