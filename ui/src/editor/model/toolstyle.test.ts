import { describe, expect, it } from 'vitest';
import { defaultStyle } from './style';
import { recall, remember, toolFor } from './toolstyle';

describe('per-tool style memory', () => {
  const defaults = defaultStyle(1);

  it('gives a tool its own last-used size and keeps colour shared', () => {
    let mem = remember({}, 'pen', { width: 20, color: '#00ff00' });
    mem = remember(mem, 'text', { fontSize: 48 });
    const current = { ...defaults, width: 20, color: '#00ff00' };
    // Switching to rect: its size is the default, the colour carries over.
    expect(recall(mem, 'rect', current, defaults)).toMatchObject({ width: defaults.width, color: '#00ff00' });
    expect(recall(mem, 'pen', { ...current, width: 3 }, defaults)).toMatchObject({ width: 20 });
    expect(recall(mem, 'text', current, defaults)).toMatchObject({ fontSize: 48 });
  });

  it('only remembers per-tool fields', () => {
    const mem = remember({}, 'arrow', { color: '#123456', effect: 'blur' });
    expect(mem.arrow ?? {}).toEqual({});
  });

  it('merges successive changes', () => {
    let mem = remember({}, 'rect', { width: 9 });
    mem = remember(mem, 'rect', { fill: true });
    expect(mem.rect).toEqual({ width: 9, fill: true });
  });

  it('remembers effect strengths and the erase fill for the effects tool', () => {
    let mem = remember({}, 'blur', { pixelSize: 20, blurRadius: 30, eraseFill: '#ffffff', effect: 'erase' });
    expect(mem.blur).toEqual({ pixelSize: 20, blurRadius: 30, eraseFill: '#ffffff' });
    mem = remember(mem, toolFor('erase'), { eraseFill: null });
    expect(recall(mem, 'blur', defaults, defaults)).toMatchObject({ pixelSize: 20, eraseFill: null });
    expect(toolFor('erasetext')).toBe('blur');
    expect(toolFor('blur')).toBe('blur');
    expect(toolFor('rect')).toBe('rect');
  });
});
