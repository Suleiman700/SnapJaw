<script lang="ts">
  import { t } from '../lib/i18n';
  import type { Settings } from '../lib/settings-types';
  import * as api from './api';

  let { settings = $bindable() }: { settings: Settings } = $props();
  let error = $state('');

  async function showLogs() {
    error = '';
    try {
      await api.openLogFolder();
    } catch (e) {
      error = String(e);
    }
  }
</script>

<section class="tab">
  <label class="row"><input type="checkbox" bind:checked={settings.general.launch_at_login} /> {t('settings.general.launchAtLogin')}</label>
  <div class="field">
    <label class="row"><input type="checkbox" bind:checked={settings.general.show_tray_icon} /> {t('settings.general.trayIcon')}</label>
    {#if !settings.general.show_tray_icon}
      <p class="hint">{t('settings.general.trayHint')}</p>
    {/if}
  </div>
  <label class="field">
    <span>{t('settings.general.theme')}</span>
    <select bind:value={settings.general.theme}>
      <option value="system">{t('settings.general.theme.system')}</option>
      <option value="light">{t('settings.general.theme.light')}</option>
      <option value="dark">{t('settings.general.theme.dark')}</option>
    </select>
  </label>
  <label class="field">
    <span>{t('settings.general.language')}</span>
    <select bind:value={settings.general.language} disabled>
      <option value="en">English</option>
    </select>
    <span class="hint">{t('settings.general.languageHint')}</span>
  </label>
  <div class="field">
    <span>{t('settings.general.logs')}</span>
    <button onclick={() => void showLogs()}>{t('settings.general.openLogs')}</button>
    <p class="hint">{t('settings.general.logsHint')}</p>
    {#if error}<p class="error">{error}</p>{/if}
  </div>
</section>
