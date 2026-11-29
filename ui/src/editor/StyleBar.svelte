<script lang="ts">
  import { t } from '../lib/i18n';
  import { FONT_RANGE, WIDTH_RANGE } from './model/slider';
  import { PALETTE } from './model/style';
  import SizeSlider from './SizeSlider.svelte';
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
    /** `live`: a slider is being dragged; the change is committed on release. */
    onStyle: (patch: Partial<Style>, live?: boolean) => void;
    onResetCrop: () => void;
  } = $props();

  const COLOR = ['arrow', 'line', 'rect', 'ellipse', 'pen', 'highlighter', 'text', 'step'];
  const WIDTH = ['arrow', 'line', 'rect', 'ellipse', 'pen', 'highlighter'];
  const SIZE = ['text', 'step'];
  const FILL = ['rect', 'ellipse'];

  // The selected shape's controls win over the tool's.
  const kind = $derived<string>(selected?.kind ?? tool);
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
    <SizeSlider
      label={t('editor.style.width')}
      value={style.width}
      range={WIDTH_RANGE}
      preview="stroke"
      color={style.color}
      {density}
      onlive={(width) => onStyle({ width }, true)}
      oncommit={(width) => onStyle({ width })}
    />
  {/if}
  {#if SIZE.includes(kind)}
    <SizeSlider
      label={t('editor.style.fontSize')}
      value={style.fontSize}
      range={FONT_RANGE}
      preview="text"
      color={style.color}
      {density}
      onlive={(fontSize) => onStyle({ fontSize }, true)}
      oncommit={(fontSize) => onStyle({ fontSize })}
    />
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
