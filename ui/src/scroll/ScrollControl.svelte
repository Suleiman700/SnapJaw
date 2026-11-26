<script lang="ts">
  import { onMount } from 'svelte';
  import { t } from '../lib/i18n';
  import * as api from './api';
  import { progressText, type Progress } from './progress';

  let progress = $state<Progress>({ frames: 0, height: 0, running: true });
  let asked = $state(false);

  async function refresh() {
    asked = false;
    progress = await api.progress().catch(() => progress);
  }

  function stop() {
    asked = true;
    void api.stop();
  }

  function cancel() {
    asked = true;
    void api.cancel();
  }

  onMount(() => {
    void refresh();
    const unlisten = [api.onProgress((p) => (progress = p)), api.onStart(() => void refresh())];
    return () => unlisten.forEach((u) => void u.then((f) => f()));
  });
</script>

<div class="control">
  <span class="dot" class:running={progress.running && !asked} aria-hidden="true"></span>
  <div class="text">
    <span role="status" aria-live="polite">{progressText(progress)}</span>
    <span class="hint">{t('scroll.escHint')}</span>
  </div>
  <button class="primary" disabled={asked} onclick={stop}>{t('scroll.stop')}</button>
  <button class="ghost" disabled={asked} onclick={cancel}>{t('common.cancel')}</button>
</div>

<style>
  .control {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr) auto auto;
    align-items: center;
    gap: 10px;
    block-size: 100vh;
    box-sizing: border-box;
    padding-inline: 14px;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    user-select: none;
  }

  .dot {
    inline-size: 10px;
    block-size: 10px;
    border-radius: 50%;
    background: var(--text-muted);
  }

  .dot.running {
    background: var(--danger);
    animation: pulse 1s ease-in-out infinite;
  }

  .text {
    display: grid;
    min-inline-size: 0;
    line-height: 1.25;
  }

  .text span {
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  .hint {
    font-size: 11px;
    color: var(--text-muted);
  }

  @keyframes pulse {
    50% {
      opacity: 0.35;
    }
  }
</style>
