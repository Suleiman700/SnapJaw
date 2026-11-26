<script lang="ts">
  import { t } from './i18n';

  type Choice = { value: string; label: string; primary?: boolean };

  let {
    open,
    title,
    message,
    choices,
    onchoose,
    oncancel,
  }: {
    open: boolean;
    title: string;
    message: string;
    choices: Choice[];
    onchoose: (value: string) => void;
    oncancel: () => void;
  } = $props();

  let cancelButton = $state<HTMLButtonElement>();

  $effect(() => {
    if (open) queueMicrotask(() => cancelButton?.focus());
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
    <div class="dialog" role="dialog" aria-modal="true" aria-labelledby="choice-title" aria-describedby="choice-message">
      <h2 id="choice-title">{title}</h2>
      <p id="choice-message">{message}</p>
      <div class="buttons">
        <button bind:this={cancelButton} onclick={oncancel}>{t('common.cancel')}</button>
        {#each choices as c (c.value)}
          <button class={c.primary ? 'primary' : ''} onclick={() => onchoose(c.value)}>{c.label}</button>
        {/each}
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
    inline-size: min(480px, calc(100vw - 48px));
    padding: 20px;
    border-radius: var(--radius);
    background: var(--surface);
    box-shadow: var(--shadow);
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 8px;
  }
</style>
