<script lang="ts">
  import Icon from '../lib/Icon.svelte';
  import type { IconName } from '../lib/icons';
  import { t } from '../lib/i18n';
  import { tooltip } from '../lib/tooltip';
  import { EFFECT_MODES } from './model/effects';
  import type { EffectMode } from './model/types';

  let {
    mode,
    active,
    open,
    keys,
    onSelect,
    onToggle,
    onPick,
  }: {
    /** The effect the tool draws (its icon). */
    mode: EffectMode;
    /** The effects tool is the current tool. */
    active: boolean;
    open: boolean;
    /** Shortcut: picks the tool, then cycles its effects. */
    keys: string;
    onSelect: () => void;
    onToggle: () => void;
    onPick: (mode: EffectMode) => void;
  } = $props();

  const EFFECT_ICON: Record<EffectMode, IconName> = { blur: 'blur', pixelate: 'pixelate', erase: 'erase', eraseText: 'eraseText' };
  const LABEL = {
    blur: 'editor.effect.blur',
    pixelate: 'editor.effect.pixelate',
    erase: 'editor.effect.erase',
    eraseText: 'editor.effect.eraseText',
  } as const;
  /** Holding the button this long opens the menu. */
  const LONG_PRESS_MS = 400;

  let pressTimer = 0;
  let longPressed = false;
  const label = $derived(t('editor.effect.tip', { effect: t(LABEL[mode]) }));

  function down(e: PointerEvent) {
    if (e.button !== 0) return;
    longPressed = false;
    window.clearTimeout(pressTimer);
    pressTimer = window.setTimeout(() => {
      longPressed = true;
      if (!open) onToggle();
    }, LONG_PRESS_MS);
  }

  function cancelPress() {
    window.clearTimeout(pressTimer);
  }

  /** First click picks the tool; a click on the active tool opens the menu. */
  function click() {
    if (longPressed) {
      longPressed = false;
      return;
    }
    if (active) onToggle();
    else onSelect();
  }
</script>

<div class="fx">
  <button
    class="main"
    type="button"
    aria-label={label}
    aria-keyshortcuts={keys}
    aria-pressed={active}
    onpointerdown={down}
    onpointerup={cancelPress}
    onpointerleave={cancelPress}
    onclick={click}
    use:tooltip={{ label, keys }}
  >
    <Icon name={EFFECT_ICON[mode]} />
  </button>
  <button
    class="more"
    type="button"
    aria-label={t('editor.effect.menu')}
    aria-haspopup="menu"
    aria-expanded={open}
    onclick={onToggle}
    use:tooltip={{ label: t('editor.effect.menu') }}
  >
    <Icon name="chevron" size={12} />
  </button>
  {#if open}
    <div class="pop" role="menu" aria-label={t('editor.effect.menu')}>
      {#each EFFECT_MODES as m (m)}
        <button class="item" type="button" role="menuitemradio" aria-checked={m === mode} onclick={() => onPick(m)}>
          <Icon name={EFFECT_ICON[m]} size={16} />
          <span class="name">{t(LABEL[m])}</span>
          {#if m === mode}<Icon name="check" size={14} />{/if}
        </button>
      {/each}
      <p class="hint"><kbd>{keys}</kbd> {t('editor.effect.cycle')}</p>
    </div>
  {/if}
</div>

<style>
  .fx {
    position: relative;
    display: flex;
    align-items: center;
  }

  .main,
  .more {
    padding: 0;
    border: none;
    background: transparent;
    color: var(--text);
    transition:
      background-color 120ms ease,
      color 120ms ease;
  }

  .main {
    inline-size: 32px;
    min-inline-size: 32px;
    block-size: 32px;
    min-block-size: 32px;
    border-radius: 8px;
  }

  .more {
    inline-size: 14px;
    min-inline-size: 14px;
    block-size: 32px;
    min-block-size: 32px;
    margin-inline-start: -2px;
    border-radius: 6px;
    color: var(--text-muted);
  }

  .main:hover,
  .more:hover,
  .more[aria-expanded='true'] {
    background: var(--surface-2);
  }

  .main:active {
    background: var(--surface-3);
  }

  .main[aria-pressed='true'] {
    background: var(--accent);
    color: var(--accent-text);
    box-shadow: 0 1px 2px rgb(0 0 0 / 0.2);
  }

  .main[aria-pressed='true']:hover {
    background: var(--accent);
    filter: brightness(1.06);
  }

  .pop {
    position: absolute;
    inset-block-start: calc(100% + 8px);
    inset-inline-start: 0;
    z-index: 30;
    display: flex;
    flex-direction: column;
    gap: 2px;
    inline-size: 190px;
    padding: 6px;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--surface);
    box-shadow: var(--shadow);
    color: var(--text);
  }

  .item {
    justify-content: flex-start;
    gap: 8px;
    min-block-size: 30px;
    padding-inline: 8px;
    border: none;
    border-radius: 6px;
    background: transparent;
    color: inherit;
    font-size: 13px;
    text-align: start;
  }

  .item:hover,
  .item:focus-visible {
    background: var(--surface-2);
  }

  .item[aria-checked='true'] {
    color: var(--accent);
  }

  .name {
    flex: 1;
  }

  .hint {
    padding-block: 6px 2px;
    padding-inline: 8px;
    color: var(--text-muted);
    font-size: 12px;
  }

  kbd {
    padding-inline: 4px;
    border-radius: 3px;
    background: color-mix(in srgb, currentColor 12%, transparent);
    font-family: var(--mono);
    font-size: 11px;
  }

  @media (prefers-reduced-motion: reduce) {
    .main,
    .more {
      transition: none;
    }
  }
</style>
