<script lang="ts">
  import { onMount } from 'svelte';
  import Icon from '../lib/Icon.svelte';
  import { t } from '../lib/i18n';
  import { loadRgba } from '../lib/images';
  import * as api from './api';
  import { movedBeyond, nextZoom, opacityFromPercent } from './gesture';

  let host = $state<HTMLDivElement>();
  let failed = $state(false);
  let opacity = $state(1);

  // Imperative state (not rendered).
  let zoom = 1;
  let wanted: number | null = null;
  let sending = false;
  let press: { x: number; y: number } | null = null;

  async function load() {
    try {
      const i = await api.init();
      if (!i) {
        failed = true;
        return;
      }
      const canvas = await loadRgba(i.imageUrl, i.width, i.height);
      canvas.className = 'image';
      host!.replaceChildren(canvas);
      zoom = i.zoom;
    } catch {
      failed = true;
    }
  }

  /** Send the latest wanted zoom; wheel events that arrive meanwhile are merged. */
  async function flushZoom() {
    if (sending || wanted === null) return;
    sending = true;
    const next = wanted;
    wanted = null;
    try {
      zoom = await api.zoomTo(next);
    } catch {
      // Keep the current size.
    } finally {
      sending = false;
    }
    void flushZoom();
  }

  function onWheel(e: WheelEvent) {
    e.preventDefault();
    wanted = nextZoom(wanted ?? zoom, e.deltaY, e.deltaMode);
    void flushZoom();
  }

  const onBar = (e: Event) => (e.target as HTMLElement | null)?.closest('.bar') != null;

  function onDown(e: PointerEvent) {
    if (e.button !== 0 || onBar(e)) return;
    press = { x: e.screenX, y: e.screenY };
  }

  function onMove(e: PointerEvent) {
    // Only a press that moves becomes a window drag, so double-clicks still arrive.
    if (press && (e.buttons & 1) === 1 && movedBeyond(press, { x: e.screenX, y: e.screenY })) {
      press = null;
      void api.startDrag();
    }
  }

  function onDouble(e: MouseEvent) {
    if (!onBar(e)) void api.edit();
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === 'Escape') void api.close();
  }

  onMount(() => {
    void load();
    const target = host;
    target?.addEventListener('wheel', onWheel, { passive: false });
    return () => target?.removeEventListener('wheel', onWheel);
  });
</script>

<svelte:window onkeydown={onKey} />

<div
  class="pin"
  role="presentation"
  title={t('pin.hint')}
  onpointerdown={onDown}
  onpointermove={onMove}
  onpointerup={() => (press = null)}
  ondblclick={onDouble}
>
  <div class="host" bind:this={host} style:opacity></div>
  {#if failed}
    <p class="failed">{t('pin.failed')}</p>
  {/if}
  <div class="bar">
    <input
      type="range"
      min="20"
      max="100"
      step="5"
      value={Math.round(opacity * 100)}
      aria-label={t('pin.opacity')}
      title={t('pin.opacity')}
      oninput={(e) => (opacity = opacityFromPercent(e.currentTarget.valueAsNumber))}
    />
    <button class="icon ghost" title={t('pin.close')} aria-label={t('pin.close')} onclick={() => void api.close()}>
      <Icon name="close" size={16} />
    </button>
  </div>
</div>

<style>
  .pin {
    position: fixed;
    inset: 0;
    overflow: hidden;
    cursor: grab;
  }

  .host {
    position: absolute;
    inset: 0;
  }

  .host :global(canvas.image) {
    display: block;
    inline-size: 100%;
    block-size: 100%;
  }

  .failed {
    position: absolute;
    inset: 0;
    margin: 0;
    display: grid;
    place-items: center;
    background: var(--surface);
    color: var(--text-muted);
  }

  .bar {
    position: absolute;
    inset-inline: 6px;
    inset-block-end: 6px;
    display: flex;
    align-items: center;
    gap: 6px;
    padding-block: 2px;
    padding-inline: 8px;
    border-radius: 8px;
    background: var(--surface);
    box-shadow: 0 1px 4px rgba(0, 0, 0, 0.3);
    opacity: 0;
    transition: opacity 120ms;
    cursor: default;
  }

  .pin:hover .bar {
    opacity: 0.95;
  }

  .bar input {
    flex: 1;
    min-inline-size: 0;
  }

  /* Too small for the controls: Esc and double-click still work. */
  @media (max-width: 120px), (max-height: 60px) {
    .bar {
      display: none;
    }
  }
</style>
