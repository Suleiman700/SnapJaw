<script lang="ts">
  import { t } from '../lib/i18n';
  import { tooltip } from '../lib/tooltip';
  import { MAX_PADDING } from './model/shapes';

  let {
    open,
    background,
    padding,
    onToggle,
    onBackground,
    onPadding,
  }: {
    open: boolean;
    background: string | null;
    padding: number;
    onToggle: () => void;
    onBackground: (bg: string | null) => void;
    /** `live` while the slider is dragged. */
    onPadding: (padding: number, live: boolean) => void;
  } = $props();

  const PRESETS: { value: string | null; label: 'editor.canvas.transparent' | 'editor.canvas.white' | 'editor.canvas.black' }[] = [
    { value: null, label: 'editor.canvas.transparent' },
    { value: '#ffffff', label: 'editor.canvas.white' },
    { value: '#000000', label: 'editor.canvas.black' },
  ];
  const custom = $derived(background !== null && background !== '#ffffff' && background !== '#000000');
</script>

<div class="canvas-control">
  <button class="chip" aria-expanded={open} aria-haspopup="dialog" onclick={onToggle} use:tooltip={{ label: t('editor.canvas.tip'), side: 'above' }}>
    <span class="dot" class:clear={background === null} style:background={background ?? undefined} aria-hidden="true"></span>
    {t('editor.canvas.title')}
    {#if padding > 0}<span class="pad">+{padding}</span>{/if}
  </button>
  {#if open}
    <div class="pop" role="dialog" aria-label={t('editor.canvas.title')}>
      <p class="hint">{t('editor.canvas.hint')}</p>
      <div class="row" role="radiogroup" aria-label={t('editor.canvas.background')}>
        <span class="label">{t('editor.canvas.background')}</span>
        {#each PRESETS as p (p.label)}
          <button
            class="well"
            class:clear={p.value === null}
            role="radio"
            aria-checked={background === p.value}
            use:tooltip={{ label: t(p.label) }}
            aria-label={t(p.label)}
            style:background={p.value ?? undefined}
            onclick={() => onBackground(p.value)}
          ></button>
        {/each}
        <label class="well custom" class:on={custom} style:--pick={custom ? background : undefined} use:tooltip={{ label: t('editor.canvas.custom') }}>
          <input
            type="color"
            aria-label={t('editor.canvas.custom')}
            value={custom ? background : '#3a6ea5'}
            onchange={(e) => onBackground(e.currentTarget.value)}
          />
        </label>
      </div>
      <label class="row">
        <span class="label">{t('editor.canvas.padding')}</span>
        <input
          class="slider"
          type="range"
          min="0"
          max={MAX_PADDING}
          step="1"
          value={padding}
          oninput={(e) => onPadding(Number(e.currentTarget.value), true)}
          onchange={(e) => onPadding(Number(e.currentTarget.value), false)}
        />
        <output class="num">{padding}<small>px</small></output>
      </label>
    </div>
  {/if}
</div>

<style>
  .canvas-control {
    position: relative;
  }

  .chip {
    min-block-size: 22px;
    padding-block: 0;
    padding-inline: 8px;
    gap: 6px;
    border-color: transparent;
    background: transparent;
    color: inherit;
    font-size: 12px;
  }

  .chip[aria-expanded='true'] {
    background: var(--surface-2);
  }

  .dot {
    inline-size: 10px;
    block-size: 10px;
    border-radius: 3px;
    box-shadow: inset 0 0 0 1px var(--border);
  }

  .clear {
    background-color: var(--checker-a);
    background-image:
      linear-gradient(45deg, var(--checker-b) 25%, transparent 25%, transparent 75%, var(--checker-b) 75%),
      linear-gradient(45deg, var(--checker-b) 25%, transparent 25%, transparent 75%, var(--checker-b) 75%);
    background-position:
      0 0,
      4px 4px;
    background-size: 8px 8px;
  }

  .pad {
    font-family: var(--mono);
    color: var(--text-muted);
  }

  .pop {
    position: absolute;
    inset-block-end: calc(100% + 8px);
    inset-inline-start: 0;
    z-index: 20;
    display: flex;
    flex-direction: column;
    gap: 12px;
    inline-size: 300px;
    padding: 12px;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--surface);
    box-shadow: var(--shadow);
    color: var(--text);
  }

  .hint {
    color: var(--text-muted);
    font-size: 12px;
  }

  .row {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .label {
    inline-size: 76px;
    color: var(--text-muted);
  }

  .well {
    position: relative;
    inline-size: 24px;
    min-inline-size: 24px;
    block-size: 24px;
    min-block-size: 24px;
    padding: 0;
    border: none;
    border-radius: 6px;
    box-shadow: inset 0 0 0 1px var(--border);
  }

  .well[aria-checked='true'],
  .well.on {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }

  .custom {
    overflow: hidden;
    background: conic-gradient(from 90deg, #e5484d, #ffc53d, #46a758, #0090ff, #8e4ec6, #e5484d);
  }

  .custom.on {
    background: var(--pick);
  }

  .custom input {
    position: absolute;
    inset: 0;
    inline-size: 100%;
    block-size: 100%;
    opacity: 0;
  }

  input[type='range'] {
    flex: 1;
  }

  .num {
    min-inline-size: 44px;
    font-family: var(--mono);
    font-variant-numeric: tabular-nums;
    text-align: end;
  }

  .num small {
    color: var(--text-muted);
  }
</style>
