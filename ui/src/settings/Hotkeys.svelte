<script lang="ts">
  import { t, type StringKey } from '../lib/i18n';
  import type { AfterCapture, HotkeyAction, HotkeyBinding, Settings } from '../lib/settings-types';
  import * as api from './api';
  import { changedActions } from './form';
  import HotkeyRecorder from './HotkeyRecorder.svelte';
  import {
    ACTION_MODE,
    flagsFor,
    freezeApplies,
    freezeToOverride,
    isCaptureAction,
    isToolAction,
    overrideToFreeze,
    type Flag,
    type HotkeyIssue,
    type HotkeyStatus,
    type Override,
  } from './hotkeys';

  let {
    settings = $bindable(),
    saved,
    status,
  }: {
    settings: Settings;
    saved: Settings;
    status: Partial<Record<HotkeyAction, HotkeyStatus>>;
  } = $props();

  const isMac = navigator.userAgent.includes('Mac');
  const DELAYS = [0, 3, 5, 10];
  const AFTER: AfterCapture[] = ['open_editor', 'instant', 'copy_with_preview', 'pin'];

  let issues = $state.raw<HotkeyIssue[]>([]);
  let timer = 0;

  // Re-check the edited bindings whenever any of them changes.
  $effect(() => {
    const bindings = JSON.parse(JSON.stringify(settings.hotkeys)) as HotkeyBinding[];
    window.clearTimeout(timer);
    timer = window.setTimeout(() => {
      api.hotkeyCheck(bindings).then((r) => (issues = r), () => {});
    }, 150);
  });

  const changed = $derived(changedActions(settings, saved));

  function flagText(f: Flag): string {
    if (f.kind === 'conflict') return t('settings.hotkeys.flag.conflict', { other: t(`action.${f.with}` as StringKey) });
    return t(`settings.hotkeys.flag.${f.kind}` as StringKey);
  }

  async function reset() {
    settings.hotkeys = await api.defaultHotkeys();
  }
</script>

<section class="tab">
  <table class="hotkeys">
    <thead>
      <tr>
        <th scope="col">{t('settings.hotkeys.action')}</th>
        <th scope="col">{t('settings.hotkeys.shortcut')}</th>
        <th scope="col">{t('settings.hotkeys.mode')}</th>
        <th scope="col">{t('settings.hotkeys.delay')}</th>
        <th scope="col">{t('settings.hotkeys.freeze')}</th>
        <th scope="col">{t('settings.hotkeys.after')}</th>
      </tr>
    </thead>
    <tbody>
      {#each settings.hotkeys as binding (binding.action)}
        {@const flags = flagsFor(binding.action, issues, status, changed.has(binding.action))}
        {@const capture = isCaptureAction(binding.action)}
        {@const tool = isToolAction(binding.action)}
        {@const mode = ACTION_MODE[binding.action]}
        <tr class:problem={flags.some((f) => f.kind !== 'not_available')}>
          <th scope="row">{t(`action.${binding.action}` as StringKey)}</th>
          <td>
            <HotkeyRecorder bind:value={binding.accelerator} {isMac} />
            {#each flags as f, i (i)}
              <span class="badge {f.kind === 'not_available' ? '' : 'danger'}">{flagText(f)}</span>
            {/each}
          </td>
          <td class="muted">{mode ? t(mode) : '—'}</td>
          <td>
            {#if capture}
              <select bind:value={binding.delay_secs} aria-label={t('settings.hotkeys.delay')}>
                {#each DELAYS as d (d)}
                  <option value={d}>{d === 0 ? t('settings.hotkeys.noDelay') : t('settings.hotkeys.delaySeconds', { n: d })}</option>
                {/each}
              </select>
            {:else}—{/if}
          </td>
          <td>
            {#if freezeApplies(binding.action)}
              <select
                value={freezeToOverride(binding.freeze)}
                aria-label={t('settings.hotkeys.freeze')}
                onchange={(e) => (binding.freeze = overrideToFreeze(e.currentTarget.value as Override))}
              >
                <option value="default">{t('settings.hotkeys.useDefault')}</option>
                <option value="on">{t('settings.hotkeys.freezeOn')}</option>
                <option value="off">{t('settings.hotkeys.freezeOff')}</option>
              </select>
            {:else if capture && !tool}
              <span class="muted">{t('settings.hotkeys.freezeLive')}</span>
            {:else}—{/if}
          </td>
          <td>
            {#if capture && !tool}
              <select
                value={binding.after_capture ?? 'default'}
                aria-label={t('settings.hotkeys.after')}
                onchange={(e) => {
                  const v = e.currentTarget.value;
                  binding.after_capture = v === 'default' ? null : (v as AfterCapture);
                }}
              >
                <option value="default">{t('settings.hotkeys.useDefault')}</option>
                {#each AFTER as a (a)}
                  <option value={a}>{t(`after.${a}` as StringKey)}</option>
                {/each}
              </select>
            {:else}—{/if}
          </td>
        </tr>
      {/each}
    </tbody>
  </table>
  <div class="inline">
    <button onclick={() => void reset()}>{t('settings.hotkeys.reset')}</button>
    <span class="hint">{t('settings.hotkeys.saveHint')}</span>
  </div>
</section>

<style>
  .hotkeys {
    border-collapse: collapse;
    inline-size: 100%;
  }

  th,
  td {
    padding-block: 6px;
    padding-inline: 8px;
    border-block-end: 1px solid var(--border);
    text-align: start;
    vertical-align: middle;
  }

  thead th {
    font-size: 12px;
    font-weight: 600;
    color: var(--text-muted);
  }

  tbody th {
    font-weight: 500;
    white-space: nowrap;
  }

  td .badge {
    margin-inline-start: 6px;
  }

  tr.problem {
    background: var(--danger-soft);
  }

  tr.problem th {
    color: var(--danger);
  }
</style>
