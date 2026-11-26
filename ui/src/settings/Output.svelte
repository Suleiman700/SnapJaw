<script lang="ts">
  import { t, type StringKey } from '../lib/i18n';
  import type { AfterCapture, ImageFormat, OutputResolution, Settings } from '../lib/settings-types';
  import * as api from './api';

  let { settings = $bindable() }: { settings: Settings } = $props();

  const AFTER: AfterCapture[] = ['open_editor', 'instant', 'copy_with_preview', 'pin'];
  const FORMATS: ImageFormat[] = ['png', 'jpeg', 'webp'];
  const RESOLUTIONS: OutputResolution[] = ['native', 'standard'];
  const TOKENS = ['app', 'stamp', 'rand', 'date', 'time', 'day', 'month', 'year', 'hour', 'minute', 'second', 'mode', 'n'];

  let example = $state('');
  let timer = 0;

  $effect(() => {
    const pattern = settings.output.filename_pattern;
    const format = settings.output.format;
    window.clearTimeout(timer);
    timer = window.setTimeout(() => {
      api.filenamePreview(pattern, format).then(
        (name) => (example = name),
        () => (example = ''),
      );
    }, 150);
  });

  async function chooseFolder() {
    const path = await api.pickFolder(t('settings.output.chooseFolder'));
    if (path) settings.output.save_folder = path;
  }
</script>

<section class="tab">
  <label class="field">
    <span>{t('settings.output.defaultAction')}</span>
    <select bind:value={settings.output.default_action}>
      {#each AFTER as a (a)}
        <option value={a}>{t(`after.${a}` as StringKey)}</option>
      {/each}
    </select>
  </label>
  <div class="field">
    <label class="row"><input type="checkbox" bind:checked={settings.output.copy_to_clipboard} /> {t('settings.output.copy')}</label>
    <label class="row"><input type="checkbox" bind:checked={settings.output.save_to_file} /> {t('settings.output.saveToFile')}</label>
    <p class="hint">{t('settings.output.instantHint')}</p>
  </div>
  <div class="field">
    <span>{t('settings.output.folder')}</span>
    <div class="inline">
      <span class="path">{settings.output.save_folder ?? t('settings.output.askEveryTime')}</span>
      <button onclick={() => void chooseFolder()}>{t('common.choose')}</button>
      {#if settings.output.save_folder}
        <button class="ghost" onclick={() => (settings.output.save_folder = null)}>{t('common.clear')}</button>
      {/if}
    </div>
  </div>
  <div class="field">
    <label for="pattern">{t('settings.output.pattern')}</label>
    <input id="pattern" type="text" spellcheck="false" autocomplete="off" bind:value={settings.output.filename_pattern} />
    <span class="hint">{t('settings.output.preview', { name: example })}</span>
    <span class="hint">{t('settings.output.tokens')}</span>
    <div class="inline">
      {#each TOKENS as token (token)}
        <button class="ghost token" title={t(`token.${token}` as StringKey)} onclick={() => (settings.output.filename_pattern += '{' + token + '}')}>
          <code>{'{' + token + '}'}</code>
        </button>
      {/each}
    </div>
  </div>
  <fieldset class="field">
    <legend>{t('settings.output.format')}</legend>
    {#each FORMATS as f (f)}
      <label class="row"><input type="radio" name="format" value={f} bind:group={settings.output.format} /> {t(`settings.output.format.${f}` as StringKey)}</label>
    {/each}
    {#if settings.output.format === 'png'}
      <label class="field">
        <span>{t('settings.output.pngLevel', { n: settings.output.png_level })}</span>
        <input type="range" min="1" max="9" step="1" bind:value={settings.output.png_level} />
        <span class="hint">{t('settings.output.pngHint')}</span>
      </label>
    {:else if settings.output.format === 'jpeg'}
      <label class="field">
        <span>{t('settings.output.jpegQuality', { n: settings.output.jpeg_quality })}</span>
        <input type="range" min="1" max="100" step="1" bind:value={settings.output.jpeg_quality} />
      </label>
    {:else}
      <p class="hint">{t('settings.output.webpHint')}</p>
    {/if}
  </fieldset>
  <fieldset class="field">
    <legend>{t('settings.output.resolution')}</legend>
    {#each RESOLUTIONS as r (r)}
      <label class="row"><input type="radio" name="resolution" value={r} bind:group={settings.output.resolution} /> {t(`settings.output.resolution.${r}` as StringKey)}</label>
    {/each}
  </fieldset>
</section>

<style>
  .token {
    padding-inline: 4px;
    min-block-size: 22px;
  }
</style>
