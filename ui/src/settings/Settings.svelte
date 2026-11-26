<script lang="ts">
  import { onMount } from 'svelte';
  import { t, type StringKey } from '../lib/i18n';
  import type { HotkeyAction, Settings } from '../lib/settings-types';
  import { applyTheme } from '../lib/theme';
  import * as api from './api';
  import Capture from './Capture.svelte';
  import { TABS, clone, isDirty, type Tab } from './form';
  import General from './General.svelte';
  import HistoryTab from './HistoryTab.svelte';
  import Hotkeys from './Hotkeys.svelte';
  import type { HotkeyStatus } from './hotkeys';
  import Output from './Output.svelte';
  import Permissions from './Permissions.svelte';

  const isMac = navigator.userAgent.includes('Mac');

  let saved = $state.raw<Settings | null>(null);
  let draft = $state<Settings | null>(null);
  let status = $state.raw<Partial<Record<HotkeyAction, HotkeyStatus>>>({});
  let tab = $state<Tab>('general');
  let message = $state('');
  let saving = $state(false);
  let failed = $state(false);

  const dirty = $derived(saved !== null && draft !== null && isDirty(draft, saved));

  // Preview the theme while choosing it; Revert or closing without saving undoes it.
  $effect(() => {
    if (draft) applyTheme(document.documentElement, draft.general.theme);
  });

  async function load() {
    try {
      const s = await api.getSettings();
      saved = s;
      draft = clone(s);
      status = await api.hotkeyStatus();
    } catch {
      failed = true;
    }
  }

  async function save() {
    if (!draft || saving || !dirty) return;
    saving = true;
    message = '';
    try {
      await api.saveSettings(clone(draft));
      const s = await api.getSettings();
      saved = s;
      draft = clone(s);
      status = await api.hotkeyStatus();
      message = t('settings.saved');
    } catch (e) {
      message = t('common.failed', { reason: String(e) });
    } finally {
      saving = false;
    }
  }

  function revert() {
    if (saved) draft = clone(saved);
    message = '';
  }

  /** The history folder changed (already saved): keep the other unsaved edits. */
  function locationChanged(s: Settings) {
    saved = s;
    if (draft) draft.history.location = s.history.location;
  }

  function onKey(e: KeyboardEvent) {
    if ((isMac ? e.metaKey : e.ctrlKey) && e.code === 'KeyS') {
      e.preventDefault();
      void save();
    }
  }

  onMount(() => {
    void load();
  });
</script>

<svelte:window onkeydown={onKey} />

{#if failed}
  <p class="error loading">{t('settings.loadFailed')}</p>
{:else if draft && saved}
  <div class="settings">
    <div class="tabs" role="tablist" aria-orientation="vertical">
      {#each TABS as id (id)}
        <button role="tab" id="tab-{id}" class="ghost" aria-selected={tab === id} aria-controls="panel" onclick={() => (tab = id)}>
          {t(`settings.tab.${id}` as StringKey)}
        </button>
      {/each}
    </div>
    <div class="panel" id="panel" role="tabpanel" aria-labelledby="tab-{tab}">
      <h1>{t(`settings.tab.${tab}` as StringKey)}</h1>
      {#if tab === 'general'}
        <General bind:settings={draft} />
      {:else if tab === 'capture'}
        <Capture bind:settings={draft} />
      {:else if tab === 'hotkeys'}
        <Hotkeys bind:settings={draft} {saved} {status} />
      {:else if tab === 'output'}
        <Output bind:settings={draft} />
      {:else if tab === 'history'}
        <HistoryTab bind:settings={draft} onLocationChanged={locationChanged} />
      {:else}
        <Permissions />
      {/if}
    </div>
    <footer class="footer">
      <span class="message" role="status">{dirty ? t('settings.unsaved') : message}</span>
      <button onclick={revert} disabled={!dirty || saving}>{t('common.revert')}</button>
      <button class="primary" onclick={() => void save()} disabled={!dirty || saving}>{t('common.save')}</button>
    </footer>
  </div>
{:else}
  <p class="muted loading">{t('common.loading')}</p>
{/if}

<style>
  .settings {
    display: grid;
    grid-template-columns: 180px minmax(0, 1fr);
    grid-template-rows: minmax(0, 1fr) auto;
    block-size: 100%;
  }

  .tabs {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 12px;
    border-inline-end: 1px solid var(--border);
    background: var(--surface);
  }

  .tabs button {
    justify-content: flex-start;
  }

  .tabs button[aria-selected='true'] {
    background: var(--accent-soft);
    color: var(--accent);
  }

  .panel {
    display: grid;
    align-content: start;
    gap: 16px;
    padding: 20px;
    overflow: auto;
  }

  .footer {
    grid-column: 1 / -1;
    display: flex;
    align-items: center;
    gap: 8px;
    padding-block: 10px;
    padding-inline: 16px;
    border-block-start: 1px solid var(--border);
    background: var(--surface);
  }

  .message {
    margin-inline-end: auto;
    color: var(--text-muted);
  }

  .loading {
    padding: 24px;
  }
</style>
