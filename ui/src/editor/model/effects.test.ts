import { describe, expect, it } from 'vitest';
import { EFFECT_MODES, effectKey, nextEffect } from './effects';

describe('effects tool', () => {
  it('offers blur, pixelate, erase and erase text', () => {
    expect(EFFECT_MODES).toEqual(['blur', 'pixelate', 'erase', 'eraseText']);
  });

  it('cycles modes and wraps around', () => {
    expect(nextEffect('blur')).toBe('pixelate');
    expect(nextEffect('pixelate')).toBe('erase');
    expect(nextEffect('erase')).toBe('eraseText');
    expect(nextEffect('eraseText')).toBe('blur');
  });

  it('the shortcut picks the tool first, then cycles its mode', () => {
    expect(effectKey('arrow', 'erase')).toBe('erase');
    expect(effectKey('blur', 'erase')).toBe('eraseText');
    expect(effectKey('blur', 'eraseText')).toBe('blur');
  });
});
