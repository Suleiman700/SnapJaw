<script lang="ts">
  import { onDestroy } from 'svelte';
  import Icon from '../lib/Icon.svelte';
  import { t } from '../lib/i18n';
  import * as api from './api';
  import { displayAccel } from './hotkeys';
  import { startRecording, type RecordResult } from './recorder';

  let { value = $bindable(), isMac }: { value: string | null; isMac: boolean } = $props();

  let recording = $state(false);
  let held = $state('');
  let error = $state('');
  let button: HTMLButtonElement | undefined = $state();
  let stopListening: (() => void) | null = null;

  async function start() {
    error = '';
    held = '';
    stopListening?.();
    // Global hotkeys would fire instead of reaching this window: pause them first.
    await api.hotkeysSuspend(true).catch(() => {});
    recording = true;
    // WKWebView does not focus a clicked <button>, so keys are heard on the window
    // (startRecording) and "clicked away" is a pointerdown outside, not blur.
    button?.focus();
    stopListening = startRecording(window, isMac, {
      preview: (h) => (held = h),
      result: (r) => void finish(r),
    });
    window.addEventListener('blur', onWindowBlur);
    window.addEventListener('pointerdown', onPointerDown, true);
  }

  async function finish(r: RecordResult) {
    if (r.kind === 'reserved') {
      error = t('settings.hotkeys.reserved', { shortcut: displayAccel(r.accelerator, isMac) });
      held = '';
      return;
    }
    if (r.kind === 'clear') value = null;
    if (r.kind === 'done') {
      try {
        value = await api.acceleratorCheck(r.accelerator);
      } catch (reason) {
        error = t('settings.hotkeys.rejected', { reason: String(reason) });
      }
    }
    // Keep the keyup listener: it swallows the final key's release, then removes itself.
    await end(false);
  }

  async function end(detach = true) {
    if (!recording) return;
    recording = false;
    held = '';
    if (detach) {
      stopListening?.();
      stopListening = null;
    }
    window.removeEventListener('blur', onWindowBlur);
    window.removeEventListener('pointerdown', onPointerDown, true);
    await api.hotkeysSuspend(false).catch(() => {});
  }

  const onWindowBlur = () => void end();
  const onPointerDown = (e: PointerEvent) => {
    if (!button?.contains(e.target as Node)) void end();
  };

  onDestroy(() => void end());
</script>

<span class="recorder">
  <button
    bind:this={button}
    class="combo"
    class:recording
    aria-pressed={recording}
    onclick={() => void (recording ? end() : start())}
  >
    {recording ? held || t('settings.hotkeys.record') : value ? displayAccel(value, isMac) : t('settings.hotkeys.none')}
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
