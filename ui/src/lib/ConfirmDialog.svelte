<script lang="ts">
  import { t } from './i18n';

  let {
    open,
    title,
    message,
    confirmLabel,
    danger = false,
    checkboxLabel = null,
    onconfirm,
    oncancel,
  }: {
    open: boolean;
    title: string;
    message: string;
    confirmLabel: string;
    danger?: boolean;
    checkboxLabel?: string | null;
    onconfirm: (checked: boolean) => void;
    oncancel: () => void;
  } = $props();

  let checked = $state(false);
  let cancelButton = $state<HTMLButtonElement>();

  $effect(() => {
    if (open) {
      checked = false;
      queueMicrotask(() => cancelButton?.focus());
    }
  });

  function onKey(e: KeyboardEvent) {
    if (open && e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      oncancel();
    }
  }
</script>

<svelte:window onkeydowncapture={onKey} />

{#if open}
  <div class="backdrop">
    <div class="dialog" role="alertdialog" aria-modal="true" aria-labelledby="confirm-title" aria-describedby="confirm-message">
      <h2 id="confirm-title">{title}</h2>
      <p id="confirm-message">{message}</p>
      {#if checkboxLabel}
        <label class="check"><input type="checkbox" bind:checked /> {checkboxLabel}</label>
      {/if}
      <div class="buttons">
        <button bind:this={cancelButton} onclick={oncancel}>{t('common.cancel')}</button>
        <button class={danger ? 'danger' : 'primary'} onclick={() => onconfirm(checked)}>{confirmLabel}</button>
      </div>
    </div>
  </div>
{/if}

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    display: grid;
    place-items: center;
    background: rgb(0 0 0 / 0.35);
    z-index: 100;
  }

  .dialog {
    display: grid;
    gap: 12px;
    inline-size: min(420px, calc(100vw - 48px));
    padding: 20px;
    border-radius: var(--radius);
    background: var(--surface);
    box-shadow: var(--shadow);
  }

  .check {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .buttons {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
</style>
