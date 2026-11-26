<script lang="ts">
  import { onMount } from 'svelte';
  import Icon from '../lib/Icon.svelte';
  import { t } from '../lib/i18n';
  import * as api from './api';

  const VISIBLE_MS = 6000;

  let info = $state<api.PreviewInit | null>(null);
  let hovered = false;
  let timer = 0;

  function arm() {
    window.clearTimeout(timer);
    timer = window.setTimeout(() => {
      if (!hovered) void api.dismiss();
    }, VISIBLE_MS);
  }

  async function refresh() {
    info = await api.init();
    arm();
  }

  onMount(() => {
    void refresh();
    const unlisten = api.onShow(() => void refresh());
    return () => {
      window.clearTimeout(timer);
      void unlisten.then((f) => f());
    };
  });
</script>

<svelte:body
  onmouseenter={() => {
    hovered = true;
    window.clearTimeout(timer);
  }}
  onmouseleave={() => {
    hovered = false;
    arm();
  }}
/>

<div class="preview">
  {#if info}
    <button class="thumb" title={t('preview.open')} aria-label={t('preview.open')} onclick={() => void api.open()}>
      <img src={info.thumbUrl} alt={t('preview.alt')} draggable="false" />
    </button>
    <div class="bar">
      <span>{t('preview.copied')}</span>
      <button class="icon ghost" title={t('preview.dismiss')} aria-label={t('preview.dismiss')} onclick={() => void api.dismiss()}>
        <Icon name="close" size={14} />
      </button>
    </div>
  {/if}
</div>

<style>
  .preview {
    display: grid;
    grid-template-rows: minmax(0, 1fr) auto;
    block-size: 100%;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    overflow: hidden;
  }

  .thumb {
    padding: 4px;
    border: none;
    border-radius: 0;
    background: var(--canvas);
  }

  .thumb img {
    max-inline-size: 100%;
    max-block-size: 100%;
    object-fit: contain;
  }

  .bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding-block: 2px;
    padding-inline: 8px;
    font-size: 12px;
  }
</style>
