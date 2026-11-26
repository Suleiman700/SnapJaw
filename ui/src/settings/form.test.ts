import { describe, expect, it } from 'vitest';
import type { Settings } from '../lib/settings-types';
import { changedActions, clampInt, clone, isDirty, limitValue } from './form';

const base: Settings = {
  version: 1,
  general: { launch_at_login: false, show_tray_icon: true, theme: 'system', language: 'en' },
  capture: {
    freeze: true,
    pause_media: false,
    multi_capture: false,
    gap_fill: 'black',
    multi_layout: 'keep_positions',
    stack_padding: 8,
    show_cursor: false,
    magnifier_zoom: 8,
    screen_confirm: false,
    color_format: 'hex',
  },
  hotkeys: [
    { action: 'capture_region', accelerator: 'Alt+Shift+1', delay_secs: 0, freeze: null, after_capture: null },
    { action: 'open_history', accelerator: 'Alt+Shift+H', delay_secs: 0, freeze: null, after_capture: null },
  ],
  output: {
    default_action: 'open_editor',
    copy_to_clipboard: true,
    save_to_file: true,
    save_folder: null,
    filename_pattern: '{app}_{stamp}_{rand}',
    format: 'png',
    png_level: 6,
    jpeg_quality: 85,
    resolution: 'native',
  },
  history: { enabled: true, location: null, max_age_days: 30, max_size_mb: 2048 },
};

describe('settings form', () => {
  it('clones deeply and detects changes', () => {
    const draft = clone(base);
    expect(isDirty(draft, base)).toBe(false);
    draft.capture.freeze = false;
    expect(isDirty(draft, base)).toBe(true);
    expect(base.capture.freeze).toBe(true);
  });

  it('clamps numbers and optional limits', () => {
    expect(clampInt(12.6, 1, 9)).toBe(9);
    expect(clampInt(Number.NaN, 1, 9)).toBe(1);
    expect(limitValue(false, 30, 1, 3650)).toBeNull();
    expect(limitValue(true, 0, 1, 3650)).toBe(1);
  });

  it('lists hotkey rows whose shortcut changed', () => {
    const draft = clone(base);
    draft.hotkeys[1].accelerator = 'Alt+Shift+J';
    draft.hotkeys[0].delay_secs = 3;
    expect([...changedActions(draft, base)]).toEqual(['open_history']);
  });
});
