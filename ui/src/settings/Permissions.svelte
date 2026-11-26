<script lang="ts">
  import { onMount } from 'svelte';
  import { t } from '../lib/i18n';
  import * as api from './api';

  let status = $state<api.PermissionStatus | null>(null);

  async function refresh() {
    status = await api.permissionsStatus().catch(() => null);
  }

  async function open(kind: api.PermissionKind) {
    await api.openPermissionSettings(kind).catch(() => {});
    await refresh();
  }

  onMount(() => {
    void refresh();
    // Re-check when the user comes back from System Settings (spec §5).
    const onFocus = () => void refresh();
    window.addEventListener('focus', onFocus);
    return () => window.removeEventListener('focus', onFocus);
  });

  const rows = $derived(
    status
      ? [
          { kind: 'screen_recording' as const, label: t('settings.permissions.screen'), hint: t('settings.permissions.screenHint'), granted: status.screenRecording },
          { kind: 'accessibility' as const, label: t('settings.permissions.accessibility'), hint: t('settings.permissions.accessibilityHint'), granted: status.accessibility },
        ]
      : [],
  );
</script>

<section class="tab">
  {#if status && !status.required}
    <p>{t('settings.permissions.none')}</p>
  {:else if status}
    {#each rows as row (row.kind)}
      <div class="permission">
        <div>
          <h3>{row.label}</h3>
          <p class="hint">{row.hint}</p>
        </div>
        <span class="badge {row.granted ? 'ok' : 'danger'}">
          {row.granted ? t('settings.permissions.granted') : t('settings.permissions.missing')}
        </span>
        <button onclick={() => void open(row.kind)}>{t('settings.permissions.open')}</button>
      </div>
    {/each}
    <p class="hint">{t('settings.permissions.recheck')}</p>
  {/if}
</section>

<style>
  .permission {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto auto;
    align-items: center;
    gap: 12px;
    padding: 12px;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--surface);
  }
</style>
