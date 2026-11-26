<script lang="ts">
  import Icon from '../lib/Icon.svelte';
  import { t } from '../lib/i18n';
  import * as api from './api';
  import { displayAccel, recordKey } from './hotkeys';

  let { value = $bindable(), isMac }: { value: string | null; isMac: boolean } = $props();

  let recording = $state(false);
  let error = $state('');

  async function start() {
    error = '';
    recording = true;
    // Global hotkeys would fire instead of reaching this window.
    await api.hotkeysSuspend(true).catch(() => {});
  }

  async function stop() {
    if (!recording) return;
    recording = false;
    await api.hotkeysSuspend(false).catch(() => {});
  }

  async function onKeyDown(e: KeyboardEvent) {
    if (!recording) return;
    e.preventDefault();
    e.stopPropagation();
    const r = recordKey(e, isMac);
    if (r.kind === 'pending') return;
    if (r.kind === 'clear') value = null;
    if (r.kind === 'done') {
      try {
        value = await api.acceleratorCheck(r.accelerator);
      } catch (reason) {
        error = t('settings.hotkeys.rejected', { reason: String(reason) });
      }
    }
    await stop();
  }
</script>

<span class="recorder">
  <button
    class="combo"
    class:recording
    aria-pressed={recording}
    onclick={() => void (recording ? stop() : start())}
    onkeydown={onKeyDown}
    onblur={() => void stop()}
  >
    {recording ? t('settings.hotkeys.record') : value ? displayAccel(value, isMac) : t('settings.hotkeys.none')}
  </button>
  {#if value && !recording}
    <button class="icon ghost" title={t('settings.hotkeys.clear')} aria-label={t('settings.hotkeys.clear')} onclick={() => (value = null)}>
      <Icon name="close" size={14} />
    </button>
  {/if}
  {#if recording}<span class="hint">{t('settings.hotkeys.recordHint')}</span>{/if}
  {#if error}<span class="error">{error}</span>{/if}
</span>

<style>
  .recorder {
    display: inline-flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px;
  }

  .combo {
    min-inline-size: 120px;
    font-variant-numeric: tabular-nums;
  }

  .combo.recording {
    border-color: var(--accent);
    color: var(--accent);
  }
</style>
