<script lang="ts">
  import { t, type StringKey } from '../lib/i18n';
  import type { GapFill, MultiLayout, Settings } from '../lib/settings-types';
  import { LIMITS, clampInt } from './form';

  let { settings = $bindable() }: { settings: Settings } = $props();

  const GAPS: GapFill[] = ['black', 'transparent', 'white'];
  const LAYOUTS: MultiLayout[] = ['keep_positions', 'stack_vertical', 'stack_grid'];
</script>

<section class="tab">
  <label class="row"><input type="checkbox" bind:checked={settings.capture.freeze} /> {t('settings.capture.freeze')}</label>
  <label class="row"><input type="checkbox" bind:checked={settings.capture.pause_media} disabled /> {t('settings.capture.pauseMedia')}</label>
  <label class="row"><input type="checkbox" bind:checked={settings.capture.multi_capture} /> {t('settings.capture.multi')}</label>
  <label class="field">
    <span>{t('settings.capture.gapFill')}</span>
    <select bind:value={settings.capture.gap_fill}>
      {#each GAPS as g (g)}
        <option value={g}>{t(`settings.capture.gap.${g}` as StringKey)}</option>
      {/each}
    </select>
  </label>
  <label class="field">
    <span>{t('settings.capture.layout')}</span>
    <select bind:value={settings.capture.multi_layout}>
      {#each LAYOUTS as l (l)}
        <option value={l}>{t(`settings.capture.layout.${l}` as StringKey)}</option>
      {/each}
    </select>
  </label>
  <label class="field">
    <span>{t('settings.capture.padding')}</span>
    <input
      type="number"
      min={LIMITS.stackPadding[0]}
      max={LIMITS.stackPadding[1]}
      value={settings.capture.stack_padding}
      onchange={(e) => (settings.capture.stack_padding = clampInt(e.currentTarget.valueAsNumber, ...LIMITS.stackPadding))}
    />
  </label>
  <label class="row"><input type="checkbox" bind:checked={settings.capture.show_cursor} disabled /> {t('settings.capture.showCursor')}</label>
  <label class="field">
    <span>{t('settings.capture.magnifier', { n: settings.capture.magnifier_zoom })}</span>
    <input type="range" min={LIMITS.magnifierZoom[0]} max={LIMITS.magnifierZoom[1]} step="1" bind:value={settings.capture.magnifier_zoom} />
  </label>
  <label class="row"><input type="checkbox" bind:checked={settings.capture.screen_confirm} /> {t('settings.capture.screenConfirm')}</label>
</section>
