<script lang="ts">
  import { t } from '../lib/i18n';
  import type { OcrStatus } from './api';

  let {
    notes,
    historyOn,
    ocr,
    onNotes,
    onRecognize,
    onCopyText,
  }: {
    notes: string;
    historyOn: boolean;
    ocr: OcrStatus;
    onNotes: (value: string) => void;
    onRecognize: () => Promise<string>;
    onCopyText: (text: string) => Promise<void>;
  } = $props();

  let ocrText = $state('');
  let ocrBusy = $state(false);
  let ocrError = $state('');

  async function recognize() {
    ocrBusy = true;
    ocrError = '';
    try {
      ocrText = await onRecognize();
    } catch (e) {
      ocrError = String(e);
    } finally {
      ocrBusy = false;
    }
  }
</script>

<aside class="panel">
  <section>
    <h3><label for="notes">{t('editor.notes')}</label></h3>
    <textarea id="notes" rows="8" value={notes} placeholder={t('editor.notesPlaceholder')} oninput={(e) => onNotes(e.currentTarget.value)}></textarea>
    {#if !historyOn}
      <p class="muted">{t('editor.notesNoHistory')}</p>
    {/if}
  </section>
  <section>
    <h3>{t('editor.ocr')}</h3>
    {#if !ocr.available}
      <p class="muted">{ocr.message ?? t('editor.ocrUnavailable')}</p>
      <button disabled>{t('editor.ocrRun')}</button>
    {:else}
      <p class="muted">{t('editor.ocrScope')}</p>
      <button onclick={recognize} disabled={ocrBusy}>{t('editor.ocrRun')}</button>
      {#if ocrError}
        <p class="error">{ocrError}</p>
      {/if}
      <textarea rows="6" bind:value={ocrText}></textarea>
      <button onclick={() => void onCopyText(ocrText)} disabled={!ocrText}>{t('editor.ocrCopy')}</button>
    {/if}
  </section>
</aside>

<style>
  .panel {
    display: flex;
    flex-direction: column;
    gap: 0;
    min-block-size: 0;
    overflow: auto;
    background: var(--surface);
    border-inline-start: 1px solid var(--border);
    transition: background-color 160ms ease;
  }

  section {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 8px;
    padding: 16px;
  }

  section + section {
    border-block-start: 1px solid var(--border);
  }

  h3 {
    font-size: 12px;
    font-weight: 600;
    letter-spacing: 0.01em;
  }

  p {
    font-size: 12px;
  }

  textarea {
    inline-size: 100%;
    border-radius: 8px;
    background: var(--bg);
    line-height: 1.5;
  }

  button {
    border-radius: 8px;
  }

  @media (prefers-reduced-motion: reduce) {
    .panel {
      transition: none;
    }
  }
</style>
