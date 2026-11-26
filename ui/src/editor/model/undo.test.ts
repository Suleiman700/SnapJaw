import { describe, expect, it } from 'vitest';
import { canRedo, canUndo, commit, redo, start, undo } from './undo';

describe('undo', () => {
  it('walks back and forth without limit', () => {
    let h = start(0);
    for (let i = 1; i <= 500; i += 1) h = commit(h, i);
    expect(h.present).toBe(500);
    for (let i = 0; i < 500; i += 1) h = undo(h);
    expect(h.present).toBe(0);
    expect(canUndo(h)).toBe(false);
    h = redo(redo(h));
    expect(h.present).toBe(2);
  });

  it('a new commit drops the redo branch', () => {
    let h = commit(commit(start('a'), 'b'), 'c');
    h = commit(undo(h), 'd');
    expect(h.present).toBe('d');
    expect(canRedo(h)).toBe(false);
    expect(undo(h).present).toBe('b');
  });

  it('ignores no-op commits and empty undo/redo', () => {
    const value = { x: 1 };
    const h = start(value);
    expect(commit(h, value)).toBe(h);
    expect(undo(h)).toBe(h);
    expect(redo(h)).toBe(h);
  });
});
