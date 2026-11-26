<script lang="ts">
  import { t } from '../lib/i18n';
  import { PALETTE, fontOptions, widthOptions } from './model/style';
  import type { BlurMode, Shape, Style, Tool } from './model/types';

  let {
    tool,
    style,
    selected,
    hasCrop,
    density,
    onStyle,
    onResetCrop,
  }: {
    tool: Tool;
    style: Style;
    selected: Shape | null;
    hasCrop: boolean;
    density: number;
    onStyle: (patch: Partial<Style>) => void;
    onResetCrop: () => void;
  } = $props();

  const COLOR = ['arrow', 'line', 'rect', 'ellipse', 'pen', 'highlighter', 'text', 'step'];
  const WIDTH = ['arrow', 'line', 'rect', 'ellipse', 'pen', 'highlighter'];
  const SIZE = ['text', 'step'];
  const FILL = ['rect', 'ellipse'];

  // The selected shape's controls win over the tool's.
  const kind = $derived<string>(selected?.kind ?? tool);
  const widths = $derived(widthOptions(density));
  const sizes = $derived(fontOptions(density));
</script>

<div class="stylebar">
  {#if COLOR.includes(kind)}
    <div class="group" role="radiogroup" aria-label={t('editor.style.color')}>
      {#each PALETTE as c (c)}
        <button
          class="swatch"
          role="radio"
          aria-checked={style.color === c}
          aria-label={c}
          title={c}
          style="background: {c}"
          onclick={() => onStyle({ color: c })}
        ></button>
      {/each}
      <input type="color" value={style.color} aria-label={t('editor.style.customColor')} oninput={(e) => onStyle({ color: e.currentTarget.value })} />
    </div>
  {/if}
  {#if WIDTH.includes(kind)}
    <label class="group">
      {t('editor.style.width')}
      <select value={style.width} onchange={(e) => onStyle({ width: Number(e.currentTarget.value) })}>
        {#each widths as w (w)}
          <option value={w}>{w} px</option>
        {/each}
      </select>
    </label>
  {/if}
  {#if SIZE.includes(kind)}
    <label class="group">
      {t('editor.style.fontSize')}
      <select value={style.fontSize} onchange={(e) => onStyle({ fontSize: Number(e.currentTarget.value) })}>
        {#each sizes as s (s)}
          <option value={s}>{s} px</option>
        {/each}
      </select>
    </label>
  {/if}
  {#if FILL.includes(kind)}
    <label class="group">
      <input type="checkbox" checked={style.fill} onchange={(e) => onStyle({ fill: e.currentTarget.checked })} />
      {t('editor.style.fill')}
    </label>
  {/if}
  {#if kind === 'blur'}
    <label class="group">
      {t('editor.style.effect')}
      <select value={style.blurMode} onchange={(e) => onStyle({ blurMode: e.currentTarget.value as BlurMode })}>
        <option value="pixelate">{t('editor.style.pixelate')}</option>
        <option value="blur">{t('editor.style.blur')}</option>
      </select>
    </label>
  {/if}
  {#if kind === 'crop'}
    <span class="muted">{t('editor.style.cropHint')}</span>
    <button disabled={!hasCrop} onclick={onResetCrop}>{t('editor.style.resetCrop')}</button>
  {/if}
  {#if kind === 'picker'}
    <span class="swatch current" style="background: {style.color}" aria-hidden="true"></span>
    <span class="muted">{t('editor.style.pickerHint')}</span>
  {/if}
  {#if kind === 'select'}
    <span class="muted">{t('editor.style.selectHint')}</span>
  {/if}
</div>

<style>
  .stylebar {
    grid-column: 1 / -1;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 16px;
    min-block-size: 40px;
    padding-block: 4px;
    padding-inline: 12px;
    background: var(--surface);
    border-block-end: 1px solid var(--border);
  }

  .group {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .swatch {
    inline-size: 20px;
    min-inline-size: 20px;
    block-size: 20px;
    min-block-size: 20px;
    padding: 0;
    border: 1px solid var(--border);
    border-radius: 50%;
  }

  .swatch[aria-checked='true'] {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }

  .current {
    display: inline-block;
  }

  input[type='color'] {
    inline-size: 28px;
    block-size: 24px;
    padding: 0;
    border: none;
    background: none;
  }
</style>
