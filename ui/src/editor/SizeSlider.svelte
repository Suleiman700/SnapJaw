<script lang="ts">
  import { SLIDER_STEPS, fromSlider, stepValue, toSlider, type Range } from './model/slider';

  let {
    label,
    value,
    range,
    preview,
    color,
    density,
    onlive,
    oncommit,
  }: {
    label: string;
    value: number;
    range: Range;
    /** What the swatch next to the track shows: a stroke, a letter or a block. */
    preview: 'stroke' | 'text' | 'block';
    color: string;
    /** Image pixels per screen point, so the preview shows the size at 100 %. */
    density: number;
    /** While dragging: show the value, no undo step yet. */
    onlive: (value: number) => void;
    /** Released or stepped: one undo step. */
    oncommit: (value: number) => void;
  } = $props();

  const pos = $derived(toSlider(value, range));
  const shown = $derived(Math.max(1, value / density));

  function onKey(e: KeyboardEvent) {
    const dir = e.key === 'ArrowUp' || e.key === 'ArrowRight' || e.key === 'PageUp' ? 1 : e.key === 'ArrowDown' || e.key === 'ArrowLeft' || e.key === 'PageDown' ? -1 : 0;
    if (dir === 0) return;
    e.preventDefault();
    oncommit(stepValue(value, dir, range));
  }
</script>

<label class="size">
  <span class="label">{label}</span>
  <input
    class="slider"
    type="range"
    min="0"
    max={SLIDER_STEPS}
    step="1"
    value={pos}
    aria-valuetext="{value} px"
    oninput={(e) => onlive(fromSlider(Number(e.currentTarget.value), range))}
    onchange={(e) => oncommit(fromSlider(Number(e.currentTarget.value), range))}
    onkeydown={onKey}
  />
  <span class="preview" aria-hidden="true">
    {#if preview === 'stroke'}
      <span class="stroke" style="block-size: {Math.min(22, shown)}px; background: {color}"></span>
    {:else if preview === 'block'}
      <span class="block" style="inline-size: {Math.min(22, shown)}px; block-size: {Math.min(22, shown)}px"></span>
    {:else}
      <span class="glyph" style="font-size: {Math.min(26, Math.max(9, shown))}px; color: {color}">Aa</span>
    {/if}
  </span>
  <output class="value">{value}<small>px</small></output>
</label>

<style>
  .size {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .label {
    color: var(--text-muted);
  }

  .slider {
    inline-size: 116px;
  }

  .preview {
    display: grid;
    place-items: center;
    inline-size: 30px;
    block-size: 28px;
    border-radius: 6px;
    background: var(--surface-2);
    overflow: hidden;
  }

  .stroke {
    display: block;
    inline-size: 20px;
    min-block-size: 1px;
    border-radius: 999px;
  }

  .block {
    display: block;
    min-inline-size: 2px;
    min-block-size: 2px;
    border-radius: 2px;
    background: var(--text-muted);
  }

  .glyph {
    font-weight: 600;
    line-height: 1;
  }

  .value {
    min-inline-size: 40px;
    font-family: var(--mono);
    font-size: 12px;
    font-variant-numeric: tabular-nums;
  }

  .value small {
    margin-inline-start: 1px;
    color: var(--text-muted);
  }
</style>
