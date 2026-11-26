<script lang="ts">
  import { onMount } from 'svelte';
  import ChoiceDialog from '../lib/ChoiceDialog.svelte';
  import ConfirmDialog from '../lib/ConfirmDialog.svelte';
  import { formatBytes } from '../lib/format';
  import { t } from '../lib/i18n';
  import type { Settings } from '../lib/settings-types';
  import * as api from './api';
  import { LIMITS, clampInt } from './form';

  let {
    settings = $bindable(),
    onLocationChanged,
  }: {
    settings: Settings;
    onLocationChanged: (saved: Settings) => void;
  } = $props();

  let location = $state<api.LocationInfo | null>(null);
  let stats = $state<api.HistoryStats | null>(null);
  /** A chosen folder waiting for "Move" / "Start fresh" / "Use that history". */
  let pending = $state<{ path: string | null; hasHistory: boolean } | null>(null);
  let busy = $state(false);
  let message = $state('');
  let confirmClear = $state(false);

  async function refresh() {
    location = await api.historyLocation().catch(() => null);
    stats = await api.historyStats().catch(() => null);
  }

  async function choose(path: string | null) {
    message = '';
    try {
      const info = await api.inspectHistoryFolder(path);
      if (!info.isCurrent) pending = { path, hasHistory: info.hasHistory };
    } catch (e) {
      message = t('common.failed', { reason: String(e) });
    }
  }

  async function changeFolder() {
    const path = await api.pickFolder(t('settings.history.chooseFolder'));
    if (path) await choose(path);
  }

  async function apply(mode: 'move' | 'fresh') {
    const p = pending;
    pending = null;
    if (!p) return;
    busy = true;
    message = mode === 'move' ? t('settings.history.moving') : '';
    try {
      const r = await api.changeHistoryLocation(p.path, mode);
      onLocationChanged(r.settings);
      message = r.moved
        ? t('settings.history.moved', { count: r.moved.captures, size: formatBytes(r.moved.bytes) }) +
          (r.moved.leftBehind ? ` ${t('settings.history.leftBehind', { n: r.moved.leftBehind })}` : '')
        : t('settings.history.switched');
      if (r.notice) message += ` ${r.notice}`;
      await refresh();
    } catch (e) {
      message = t('common.failed', { reason: String(e) });
    } finally {
      busy = false;
    }
  }

  async function clearAll(includeStarred: boolean) {
    confirmClear = false;
    try {
      await api.historyClear(includeStarred);
      await refresh();
    } catch (e) {
      message = t('common.failed', { reason: String(e) });
    }
  }

  onMount(() => {
    void refresh();
  });
</script>

<section class="tab">
  <label class="row"><input type="checkbox" bind:checked={settings.history.enabled} /> {t('settings.history.enabled')}</label>

  <div class="field">
    <span>{t('settings.history.location')}</span>
    <span class="path">{location ? location.path : '…'}</span>
    {#if location?.isDefault}<span class="hint">{t('settings.history.default')}</span>{/if}
    <div class="inline">
      <button onclick={() => void changeFolder()} disabled={busy}>{t('settings.history.change')}</button>
      {#if location && !location.isDefault}
        <button class="ghost" onclick={() => void choose(null)} disabled={busy}>{t('settings.history.useDefault')}</button>
      {/if}
    </div>
  </div>

  <div class="field">
    <label class="row">
      <input
        type="checkbox"
        checked={settings.history.max_age_days !== null}
        onchange={(e) => (settings.history.max_age_days = e.currentTarget.checked ? 30 : null)}
      />
      {t('settings.history.maxAge')}
      <input
        type="number"
        min={LIMITS.maxAgeDays[0]}
        max={LIMITS.maxAgeDays[1]}
        disabled={settings.history.max_age_days === null}
        value={settings.history.max_age_days ?? 30}
        onchange={(e) => (settings.history.max_age_days = clampInt(e.currentTarget.valueAsNumber, ...LIMITS.maxAgeDays))}
      />
      {t('settings.history.days')}
    </label>
    <label class="row">
      <input
        type="checkbox"
        checked={settings.history.max_size_mb !== null}
        onchange={(e) => (settings.history.max_size_mb = e.currentTarget.checked ? 2048 : null)}
      />
      {t('settings.history.maxSize')}
      <input
        type="number"
        min={LIMITS.maxSizeMb[0]}
        max={LIMITS.maxSizeMb[1]}
        disabled={settings.history.max_size_mb === null}
        value={settings.history.max_size_mb ?? 2048}
        onchange={(e) => (settings.history.max_size_mb = clampInt(e.currentTarget.valueAsNumber, ...LIMITS.maxSizeMb))}
      />
      {t('settings.history.mb')}
    </label>
    <p class="hint">{t('settings.history.starredKept')}</p>
  </div>

  <div class="field">
    {#if stats}
      <span>{t('settings.history.usage', { count: stats.count, size: formatBytes(stats.bytes) })}</span>
    {/if}
    <div class="inline">
      {#if api.HISTORY_WINDOW_READY}
        <button onclick={() => void api.openHistory()}>{t('settings.history.open')}</button>
      {/if}
      <button onclick={() => (confirmClear = true)}>{t('settings.history.clearAll')}</button>
    </div>
  </div>

  {#if message}<p role="status">{message}</p>{/if}
</section>

<ChoiceDialog
  open={pending !== null && !pending.hasHistory}
  title={t('settings.history.moveTitle')}
  message={t('settings.history.moveMessage')}
  choices={[
    { value: 'fresh', label: t('settings.history.fresh') },
    { value: 'move', label: t('settings.history.move'), primary: true },
  ]}
  onchoose={(v) => void apply(v === 'move' ? 'move' : 'fresh')}
  oncancel={() => (pending = null)}
/>

<ConfirmDialog
  open={pending !== null && pending.hasHistory}
  title={t('settings.history.useExistingTitle')}
  message={t('settings.history.useExistingMessage')}
  confirmLabel={t('settings.history.useExisting')}
  onconfirm={() => void apply('fresh')}
  oncancel={() => (pending = null)}
/>

<ConfirmDialog
  open={confirmClear}
  title={t('settings.history.clearAllTitle')}
  message={t('settings.history.clearAllMessage')}
  confirmLabel={t('settings.history.clearAllConfirm')}
  danger
  checkboxLabel={t('settings.history.clearAllStarred')}
  onconfirm={(checked) => void clearAll(checked)}
  oncancel={() => (confirmClear = false)}
/>

<style>
  input[type='number'] {
    inline-size: 96px;
  }
</style>
