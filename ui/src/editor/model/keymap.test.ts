import { describe, expect, it } from 'vitest';
import { commandFor, type KeyLike } from './keymap';

const key = (code: string, mods: Partial<KeyLike> = {}): KeyLike => ({
  key: mods.key ?? '',
  code,
  metaKey: false,
  ctrlKey: false,
  shiftKey: false,
  altKey: false,
  ...mods,
});

describe('keymap', () => {
  it('maps single letters to tools', () => {
    expect(commandFor(key('KeyA'), true)).toEqual({ kind: 'tool', tool: 'arrow' });
    expect(commandFor(key('KeyN'), false)).toEqual({ kind: 'tool', tool: 'step' });
    expect(commandFor(key('KeyQ'), false)).toBeNull();
    expect(commandFor(key('KeyA', { shiftKey: true }), false)).toBeNull();
  });

  it('uses Cmd on macOS and Ctrl elsewhere', () => {
    expect(commandFor(key('KeyZ', { metaKey: true }), true)).toEqual({ kind: 'undo' });
    expect(commandFor(key('KeyZ', { ctrlKey: true }), true)).toBeNull();
    expect(commandFor(key('KeyZ', { ctrlKey: true, shiftKey: true }), false)).toEqual({ kind: 'redo' });
    expect(commandFor(key('KeyY', { ctrlKey: true }), false)).toEqual({ kind: 'redo' });
    expect(commandFor(key('KeyY', { metaKey: true }), true)).toBeNull();
    expect(commandFor(key('KeyS', { ctrlKey: true, shiftKey: true }), false)).toEqual({ kind: 'saveAs' });
    expect(commandFor(key('KeyC', { metaKey: true }), true)).toEqual({ kind: 'copy' });
    expect(commandFor(key('Digit0', { metaKey: true }), true)).toEqual({ kind: 'zoomFit' });
  });

  it('adds a capture with Cmd/Ctrl+Shift+A', () => {
    expect(commandFor(key('KeyA', { metaKey: true, shiftKey: true }), true)).toEqual({ kind: 'addCapture' });
    expect(commandFor(key('KeyA', { ctrlKey: true, shiftKey: true }), false)).toEqual({ kind: 'addCapture' });
    expect(commandFor(key('KeyA', { metaKey: true }), true)).toBeNull();
    expect(commandFor(key('KeyA', { ctrlKey: true, shiftKey: true }), true)).toBeNull();
  });

  it('steps the size with [ and ]', () => {
    expect(commandFor(key('BracketLeft', { key: '[' }), true)).toEqual({ kind: 'smaller' });
    expect(commandFor(key('BracketRight', { key: ']' }), false)).toEqual({ kind: 'larger' });
    expect(commandFor(key('BracketRight', { metaKey: true }), true)).toBeNull();
  });

  it('handles delete and escape', () => {
    expect(commandFor(key('Backspace', { key: 'Backspace' }), true)).toEqual({ kind: 'delete' });
    expect(commandFor(key('Escape', { key: 'Escape' }), false)).toEqual({ kind: 'escape' });
  });
});
