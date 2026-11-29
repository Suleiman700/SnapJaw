import { describe, expect, it } from 'vitest';
import { displayAccel, flagsFor, isReserved, modifierPreview, freezeApplies, freezeToOverride, isCaptureAction, isToolAction, keyName, overrideToFreeze, recordKey, type KeyEventLike } from './hotkeys';

const press = (code: string, mods: Partial<KeyEventLike> = {}): KeyEventLike => ({
  key: '',
  code,
  metaKey: false,
  ctrlKey: false,
  altKey: false,
  shiftKey: false,
  ...mods,
});

describe('recording shortcuts', () => {
  it('names physical keys', () => {
    expect(keyName('KeyQ')).toBe('Q');
    expect(keyName('Digit7')).toBe('7');
    expect(keyName('Numpad3')).toBe('3');
    expect(keyName('F12')).toBe('F12');
    expect(keyName('F25')).toBeNull();
    expect(keyName('ArrowLeft')).toBe('Left');
    expect(keyName('Backquote')).toBeNull();
  });

  it('builds accelerators per platform', () => {
    expect(recordKey(press('Digit1', { altKey: true, shiftKey: true }), true)).toEqual({ kind: 'done', accelerator: 'Alt+Shift+1' });
    expect(recordKey(press('KeyA', { metaKey: true, ctrlKey: true }), true)).toEqual({ kind: 'done', accelerator: 'Super+Ctrl+A' });
    expect(recordKey(press('KeyA', { ctrlKey: true }), false)).toEqual({ kind: 'done', accelerator: 'Ctrl+A' });
    expect(recordKey(press('PrintScreen'), false)).toEqual({ kind: 'done', accelerator: 'PrintScreen' });
  });

  it('waits on modifiers, cancels on Esc, clears on Backspace', () => {
    expect(recordKey(press('ShiftLeft', { shiftKey: true }), true)).toEqual({ kind: 'pending' });
    expect(recordKey(press('Escape'), true)).toEqual({ kind: 'cancel' });
    expect(recordKey(press('Backspace'), false)).toEqual({ kind: 'clear' });
    expect(recordKey(press('Backspace', { altKey: true }), false)).toEqual({ kind: 'done', accelerator: 'Alt+Backspace' });
  });

  it('uses the physical key, whatever character macOS composes', () => {
    // Option+letter composes (å, ß, ∑) or a dead key; Shift+digit gives a symbol.
    expect(recordKey(press('KeyA', { key: 'å', altKey: true, shiftKey: true }), true)).toEqual({ kind: 'done', accelerator: 'Alt+Shift+A' });
    expect(recordKey(press('KeyE', { key: 'Dead', altKey: true }), true)).toEqual({ kind: 'done', accelerator: 'Alt+E' });
    expect(recordKey(press('Digit5', { key: '%', shiftKey: true, metaKey: true }), true)).toEqual({ kind: 'done', accelerator: 'Super+Shift+5' });
    expect(recordKey(press('Digit5', { key: '∞', altKey: true, shiftKey: true }), true)).toEqual({ kind: 'done', accelerator: 'Alt+Shift+5' });
    expect(recordKey(press('F5', { key: 'F5' }), true)).toEqual({ kind: 'done', accelerator: 'F5' });
    expect(recordKey(press('ArrowUp', { key: 'ArrowUp', ctrlKey: true }), false)).toEqual({ kind: 'done', accelerator: 'Ctrl+Up' });
    expect(recordKey(press('Slash', { key: '?', shiftKey: true, ctrlKey: true }), false)).toEqual({ kind: 'done', accelerator: 'Ctrl+Shift+Slash' });
    expect(recordKey(press('Comma', { key: '≤', altKey: true }), true)).toEqual({ kind: 'done', accelerator: 'Alt+Comma' });
    expect(recordKey(press('Space', { key: ' ', altKey: true }), true)).toEqual({ kind: 'done', accelerator: 'Alt+Space' });
  });

  it('keeps modifiers in canonical order', () => {
    const all = { metaKey: true, ctrlKey: true, altKey: true, shiftKey: true };
    expect(recordKey(press('KeyK', all), true)).toEqual({ kind: 'done', accelerator: 'Super+Ctrl+Alt+Shift+K' });
    expect(recordKey(press('KeyK', all), false)).toEqual({ kind: 'done', accelerator: 'Ctrl+Super+Alt+Shift+K' });
  });

  it('ignores a lone key that is not a shortcut key, and Esc with modifiers', () => {
    expect(recordKey(press('Backquote', { altKey: true }), true)).toEqual({ kind: 'pending' });
    expect(recordKey(press('Escape', { altKey: true }), true)).toEqual({ kind: 'pending' });
  });

  it('refuses combos macOS keeps for itself', () => {
    expect(recordKey(press('KeyQ', { metaKey: true }), true)).toEqual({ kind: 'reserved', accelerator: 'Super+Q' });
    expect(recordKey(press('KeyW', { metaKey: true }), true)).toEqual({ kind: 'reserved', accelerator: 'Super+W' });
    expect(recordKey(press('KeyH', { metaKey: true }), true)).toEqual({ kind: 'reserved', accelerator: 'Super+H' });
    expect(recordKey(press('KeyM', { metaKey: true }), true)).toEqual({ kind: 'reserved', accelerator: 'Super+M' });
    expect(recordKey(press('Tab', { metaKey: true }), true)).toEqual({ kind: 'reserved', accelerator: 'Super+Tab' });
    expect(recordKey(press('KeyQ', { metaKey: true, shiftKey: true }), true)).toEqual({ kind: 'done', accelerator: 'Super+Shift+Q' });
    expect(recordKey(press('KeyQ', { metaKey: true }), false)).toEqual({ kind: 'done', accelerator: 'Super+Q' });
    expect(isReserved('CmdOrCtrl+Q', true)).toBe(true);
    expect(isReserved('Alt+Q', true)).toBe(false);
  });

  it('previews held modifiers', () => {
    expect(modifierPreview(press('AltLeft', { altKey: true, shiftKey: true }), true)).toBe('⌥⇧');
    expect(modifierPreview(press('ControlLeft', { ctrlKey: true, metaKey: true }), false)).toBe('Ctrl+Win+');
    expect(modifierPreview(press('ShiftLeft'), true)).toBe('');
  });

  it('displays shortcuts the platform way', () => {
    expect(displayAccel('Alt+Shift+1', true)).toBe('⌥⇧1');
    expect(displayAccel('shift+cmdorctrl+Up', true)).toBe('⇧⌘↑');
    expect(displayAccel('CmdOrCtrl+Alt+H', false)).toBe('Ctrl+Alt+H');
    expect(displayAccel('Super+Shift+S', false)).toBe('Shift+Win+S');
    expect(displayAccel(null, true)).toBe('');
  });
});

describe('row flags and overrides', () => {
  it('shows live issues and the saved OS result only for unchanged rows', () => {
    const issues = [
      { action: 'capture_region' as const, kind: 'same_key' as const, with: 'capture_window' as const },
      { action: 'ocr' as const, kind: 'invalid' as const, with: null },
    ];
    const status = { capture_region: { status: 'in_use' as const }, pin_last: { status: 'not_available' as const } };
    expect(flagsFor('capture_region', issues, status, false)).toEqual([{ kind: 'conflict', with: 'capture_window' }, { kind: 'in_use' }]);
    expect(flagsFor('capture_region', issues, status, true)).toEqual([{ kind: 'conflict', with: 'capture_window' }]);
    expect(flagsFor('ocr', issues, status, true)).toEqual([{ kind: 'invalid' }]);
    expect(flagsFor('pin_last', issues, status, false)).toEqual([{ kind: 'not_available' }]);
  });

  it('maps freeze overrides and capture actions', () => {
    expect([null, true, false].map(freezeToOverride)).toEqual(['default', 'on', 'off']);
    expect(['default', 'on', 'off'].map((o) => overrideToFreeze(o as 'default' | 'on' | 'off'))).toEqual([null, true, false]);
    expect(isCaptureAction('capture_window')).toBe(true);
    expect(isCaptureAction('open_history')).toBe(false);
  });

  it('knows the tool actions', () => {
    expect(isToolAction('ocr')).toBe(true);
    expect(isToolAction('color_picker')).toBe(true);
    expect(isToolAction('ruler')).toBe(true);
    expect(isToolAction('capture_region')).toBe(false);
    expect(isCaptureAction('ruler')).toBe(true);
  });
});

describe('freeze column', () => {
  it('is fixed for scrolling capture and absent for non-captures', () => {
    expect(freezeApplies('capture_region')).toBe(true);
    expect(freezeApplies('scrolling_capture')).toBe(false);
    expect(freezeApplies('open_history')).toBe(false);
    expect(isCaptureAction('scrolling_capture')).toBe(true);
  });
});
