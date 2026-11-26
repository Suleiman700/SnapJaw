<script lang="ts">
  import { t } from '../lib/i18n';
  import * as settingsApi from '../settings/api';
  import { displayAccel } from '../settings/hotkeys';
  import Permissions from '../settings/Permissions.svelte';
  import * as api from './api';

  const isMac = navigator.userAgent.includes('Mac');
  const keys = {
    region: displayAccel('Alt+Shift+1', isMac),
    window: displayAccel('Alt+Shift+2', isMac),
    screen: displayAccel('Alt+Shift+3', isMac),
    all: displayAccel('Alt+Shift+4', isMac),
  };

  let folder = $state<string | null>(null);
  let finishing = $state(false);

  async function choose() {
    const path = await settingsApi.pickFolder(t('welcome.chooseFolder'));
    if (path) folder = path;
  }

  async function finish() {
    finishing = true;
    try {
      await api.finish(folder);
    } catch {
      finishing = false;
    }
  }
</script>

<div class="welcome">
  <header>
    <h1>{t('welcome.title')}</h1>
    <p class="muted">{t('welcome.intro')}</p>
  </header>

  <section class="card">
    <h2>{t('welcome.folderTitle')}</h2>
    <p class="hint">{t('welcome.folderHint')}</p>
    <div class="inline">
      <span class="path">{folder ?? t('welcome.noFolder')}</span>
      <button onclick={() => void choose()}>{t('common.choose')}</button>
      {#if folder}
        <button class="ghost" onclick={() => (folder = null)}>{t('common.clear')}</button>
      {/if}
    </div>
  </section>

  <section class="card">
    <h2>{t('welcome.permissionsTitle')}</h2>
    <Permissions />
  </section>

  <section class="card">
    <h2>{t('welcome.hotkeysTitle')}</h2>
    <p>{t('welcome.hotkeys', keys)}</p>
    <div><button class="ghost" onclick={() => void api.openSettings()}>{t('welcome.openSettings')}</button></div>
  </section>

  <footer>
    <button class="primary" onclick={() => void finish()} disabled={finishing}>
      {folder ? t('welcome.done') : t('welcome.skip')}
    </button>
  </footer>
</div>

<style>
  .welcome {
    display: grid;
    gap: 14px;
    align-content: start;
    block-size: 100%;
    padding: 20px;
    overflow: auto;
  }

  header {
    display: grid;
    gap: 6px;
  }

  .card {
    display: grid;
    gap: 10px;
    padding: 14px;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--surface);
  }

  footer {
    display: flex;
    justify-content: flex-end;
  }
</style>
