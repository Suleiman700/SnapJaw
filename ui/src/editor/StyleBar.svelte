<script lang="ts">
  import { t } from '../lib/i18n';
  import { tooltip } from '../lib/tooltip';
  import type { IconName } from '../lib/icons';
  import { ARROW_HEADS, type ArrowHead } from './model/arrow';
  import { EFFECT_MODES } from './model/effects';
  import { FONT_RANGE, WIDTH_RANGE, strengthRange } from './model/slider';
  import { PALETTE } from './model/style';
  import type { EffectMode, Shape, Style, Tool } from './model/types';
  import IconButton from './IconButton.svelte';
  import SizeSlider from './SizeSlider.svelte';

  let {
    tool,
    style,
    selected,
    hasCrop,
    density,
    onStyle,
    onPickEffect,
    onResetCrop,
    colorCopied = false,
    onCopyColor,
  }: {
    tool: Tool;
    style: Style;
    selected: Shape | null;
    hasCrop: boolean;
    density: number;
    /** `live`: a slider is being dragged; the change is committed on release. */
    onStyle: (patch: Partial<Style>, live?: boolean) => void;
    /** Switch the Effects tool's mode for the next area (deselects a selected blur). */
    onPickEffect: (mode: EffectMode) => void;
    onResetCrop: () => void;
    /** The picked colour was just copied (shown on the colour button). */
    colorCopied?: boolean;
    /** Copy the picked colour in the user's colour format. */
    onCopyColor: () => void;
  } = $props();

  const COLOR = ['arrow', 'line', 'rect', 'ellipse', 'pen', 'highlighter', 'text', 'step'];
  const WIDTH = ['arrow', 'line', 'rect', 'ellipse', 'pen', 'highlighter'];
  const SIZE = ['text', 'step'];
  const FILL = ['rect', 'ellipse'];

  const HEAD_ICON: Record<ArrowHead, IconName> = { plain: 'headPlain', fat: 'headFat', double: 'headDouble', none: 'headNone' };
  const HEAD_LABEL = {
    plain: 'editor.style.head.plain',
    fat: 'editor.style.head.fat',
    double: 'editor.style.head.double',
    none: 'editor.style.head.none',
  } as const;

  const EFFECT_LABEL = {
    blur: 'editor.effect.blur',
    pixelate: 'editor.effect.pixelate',
    erase: 'editor.effect.erase',
    eraseText: 'editor.effect.eraseText',
  } as const;

  // The selected shape's controls win over the tool's.
  const kind = $derived<string>(selected?.kind ?? tool);
  /** The effect being drawn or the selected effect's (`null`: not an effect). */
  const fx = $derived<EffectMode | null>(kind === 'blur' || kind === 'erase' || kind === 'erasetext' ? style.effect : null);
  /** All four modes are always offered; a selected blur area converts between blur and
   *  pixelate, while Erase / Erase text switch the tool for the next area. */
  const modes = $derived<EffectMode[]>(selected && selected.kind !== 'blur' ? [] : EFFECT_MODES);
  function pick(m: EffectMode) {
    if (selected?.kind === 'blur' && (m === 'blur' || m === 'pixelate')) onStyle({ effect: m });
    else if (selected) onPickEffect(m);
    else onStyle({ effect: m });
  }
  const strength = $derived(fx === 'blur' ? style.blurRadius : style.pixelSize);
  const custom = $derived(!PALETTE.includes(style.color.toLowerCase()));
  // A filled shape has no stroke to size.
  const showWidth = $derived(WIDTH.includes(kind) && !(FILL.includes(kind) && style.fill));
</script>

<div class="tray" role="group" aria-label={t('editor.style.title')}>
  {#if COLOR.includes(kind)}
    <div class="section swatches" role="radiogroup" aria-label={t('editor.style.color')}>
      {#each PALETTE as c (c)}
        <button
          class="swatch"
          type="button"
          role="radio"
          aria-checked={style.color.toLowerCase() === c}
          aria-label={c}
          use:tooltip={{ label: c }}
          style:--c={c}
          onclick={() => onStyle({ color: c })}
        ></button>
      {/each}
      <label class="swatch custom" class:on={custom} style:--c={custom ? style.color : undefined} use:tooltip={{ label: t('editor.style.customColor') }}>
        <input type="color" value={style.color} aria-label={t('editor.style.customColor')} onchange={(e) => onStyle({ color: e.currentTarget.value })} />
      </label>
    </div>
  {/if}

  {#if kind === 'arrow'}
    <div class="section" role="radiogroup" aria-label={t('editor.style.head')}>
      {#each ARROW_HEADS as h (h)}
        <IconButton icon={HEAD_ICON[h]} label={t(HEAD_LABEL[h])} role="radio" pressed={style.arrow === h} onclick={() => onStyle({ arrow: h })} />
      {/each}
    </div>
  {/if}

  {#if FILL.includes(kind)}
    <div class="section" role="radiogroup" aria-label={t('editor.style.fill')}>
      <IconButton icon="fillNone" label={t('editor.style.outline')} role="radio" pressed={!style.fill} onclick={() => onStyle({ fill: false })} />
      <IconButton icon="fillSolid" label={t('editor.style.filled')} role="radio" pressed={style.fill} onclick={() => onStyle({ fill: true })} />
    </div>
  {/if}

  {#if showWidth}
    <div class="section">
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
    </div>
  {/if}

  {#if SIZE.includes(kind)}
    <div class="section">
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
    </div>
  {/if}

  {#if fx && modes.length > 0}
    <div class="section seg" role="radiogroup" aria-label={t('editor.style.effect')}>
      {#each modes as m (m)}
        <button type="button" role="radio" aria-checked={fx === m} onclick={() => pick(m)}>
          {t(EFFECT_LABEL[m])}
        </button>
      {/each}
    </div>
  {/if}

  {#if fx === 'blur' || fx === 'pixelate'}
    <div class="section">
      <SizeSlider
        label={t(fx === 'blur' ? 'editor.style.radius' : 'editor.style.blockSize')}
        value={strength}
        range={strengthRange(fx)}
        preview="block"
        color={style.color}
        {density}
        onlive={(v) => onStyle(fx === 'blur' ? { blurRadius: v } : { pixelSize: v }, true)}
        oncommit={(v) => onStyle(fx === 'blur' ? { blurRadius: v } : { pixelSize: v })}
      />
    </div>
  {/if}

  {#if fx === 'erase'}
    <div class="section" role="radiogroup" aria-label={t('editor.style.eraseFill')}>
      <span class="hint">{t('editor.style.eraseFill')}</span>
      <button
        class="chip"
        type="button"
        role="radio"
        aria-checked={style.eraseFill === null}
        onclick={() => onStyle({ eraseFill: null })}
        use:tooltip={{ label: t('editor.style.fillAutoTip') }}
      >
        {t('editor.style.fillAuto')}
      </button>
      <label
        class="swatch custom"
        class:on={style.eraseFill !== null}
        style:--c={style.eraseFill ?? undefined}
        use:tooltip={{ label: t('editor.style.fillCustom') }}
      >
        <input
          type="color"
          value={style.eraseFill ?? '#ffffff'}
          aria-label={t('editor.style.fillCustom')}
          onchange={(e) => onStyle({ eraseFill: e.currentTarget.value })}
        />
      </label>
    </div>
    {#if !selected}
      <div class="section"><span class="hint">{t('editor.style.eraseHint')}</span></div>
    {/if}
  {/if}

  {#if fx === 'eraseText'}
    <div class="section">
      <span class="hint">{t(selected ? 'editor.style.erasedTextHint' : 'editor.style.eraseTextHint')}</span>
    </div>
  {/if}

  {#if kind === 'crop'}
    <div class="section">
      <span class="hint">{t('editor.style.cropHint')}</span>
      <button class="text-btn" type="button" disabled={!hasCrop} onclick={onResetCrop}>{t('editor.style.resetCrop')}</button>
    </div>
  {/if}
  {#if kind === 'picker'}
    <div class="section">
      <button
        class="pick-copy"
        type="button"
        aria-label={t('editor.style.copyColor')}
        onclick={onCopyColor}
        use:tooltip={{ label: t('editor.style.copyColor') }}
      >
        <span class="swatch current" style:--c={style.color} aria-hidden="true"></span>
        <span class="mono">{colorCopied ? t('editor.style.copied') : style.color.toUpperCase()}</span>
      </button>
      <span class="hint">{t('editor.style.pickerHint')}</span>
    </div>
  {/if}
  {#if kind === 'image'}
    <div class="section"><span class="hint">{t('editor.style.imageHint')}</span></div>
  {/if}
  {#if kind === 'spotlight'}
    <div class="section"><span class="hint">{t('editor.style.spotlightHint')}</span></div>
  {/if}
  {#if kind === 'select'}
    <div class="section"><span class="hint">{t('editor.style.selectHint')}</span></div>
  {/if}
</div>

<style>
  /* The tray hangs from the toolbar's lower edge: SnapJaw's lower jaw. */
  .tray {
    display: flex;
    align-items: center;
    min-block-size: 44px;
    padding-block: 4px;
    padding-inline: 6px;
    border: 1px solid var(--border);
    border-block-start: none;
    border-end-start-radius: 14px;
    border-end-end-radius: 14px;
    background: var(--surface);
    box-shadow: 0 8px 20px -10px rgb(0 0 0 / 0.35);
    animation: drop 140ms ease-out;
  }

  @keyframes drop {
    from {
      opacity: 0;
      translate: 0 -6px;
    }
  }

  .section {
    display: flex;
    align-items: center;
    gap: 4px;
    padding-inline: 8px;
  }

  .section + .section {
    border-inline-start: 1px solid var(--border);
  }

  .swatches {
    gap: 6px;
  }

  .swatch {
    position: relative;
    display: inline-block;
    inline-size: 20px;
    min-inline-size: 20px;
    block-size: 20px;
    min-block-size: 20px;
    padding: 0;
    border: none;
    border-radius: 50%;
    background: var(--c);
    box-shadow: inset 0 0 0 1px var(--swatch-ring);
    transition: transform 100ms ease;
  }

  .swatch:hover {
    transform: scale(1.12);
  }

  .swatch[aria-checked='true'],
  .custom.on {
    box-shadow:
      inset 0 0 0 1px var(--swatch-ring),
      0 0 0 2px var(--surface),
      0 0 0 4px var(--accent);
  }

  .custom {
    overflow: hidden;
    background: conic-gradient(from 200deg, #e5484d, #ffc53d, #46a758, #0090ff, #8e4ec6, #e5484d);
  }

  .custom.on {
    background: var(--c);
  }

  .custom input {
    position: absolute;
    inset: 0;
    inline-size: 100%;
    block-size: 100%;
    padding: 0;
    border: none;
    opacity: 0;
  }

  .current {
    inline-size: 16px;
    min-inline-size: 16px;
    block-size: 16px;
    min-block-size: 16px;
  }

  .pick-copy {
    gap: 8px;
    min-block-size: 28px;
    min-inline-size: 104px;
    padding-inline: 8px 10px;
    border-radius: 8px;
    background: transparent;
  }

  .pick-copy:hover:not(:disabled) {
    background: var(--surface-2);
  }

  .seg {
    gap: 0;
  }

  .seg button {
    min-block-size: 28px;
    padding-inline: 12px;
    border: 1px solid var(--border);
    border-radius: 0;
    background: transparent;
  }

  .seg button:first-child {
    border-start-start-radius: 8px;
    border-end-start-radius: 8px;
  }

  .seg button + button {
    border-inline-start: none;
  }

  .seg button:last-child {
    border-start-end-radius: 8px;
    border-end-end-radius: 8px;
  }

  .seg button[aria-checked='true'] {
    border-color: var(--accent);
    background: var(--accent);
    color: var(--accent-text);
  }

  .chip {
    min-block-size: 24px;
    padding-inline: 10px;
    border: 1px solid var(--border);
    border-radius: 999px;
    background: transparent;
    font-size: 12px;
  }

  .chip[aria-checked='true'] {
    border-color: var(--accent);
    background: var(--accent);
    color: var(--accent-text);
  }

  .hint {
    padding-inline: 4px;
    color: var(--text-muted);
  }

  .mono {
    font-family: var(--mono);
    font-size: 12px;
  }

  .text-btn {
    min-block-size: 28px;
    border-radius: 8px;
  }

  @media (prefers-reduced-motion: reduce) {
    .tray {
      animation: none;
    }

    .swatch {
      transition: none;
    }
  }
</style>
