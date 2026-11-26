import { describe, expect, it } from 'vitest';
import { loupeSource, sizeLabel } from './loupe';

describe('loupe', () => {
  it('centres an odd-sized source square on the cursor pixel', () => {
    // Retina: 2 frame px per CSS px; 120 CSS px loupe at dpr 2 and zoom 8 → 30 px.
    expect(loupeSource(100, 50, 2, 8, 120, 2)).toEqual({ sx: 185, sy: 85, sw: 30, sh: 30 });
  });

  it('never asks for an empty source', () => {
    expect(loupeSource(0, 0, 1, 1000, 10, 1).sw).toBe(1);
  });

  it('labels selection size in output pixels', () => {
    expect(sizeLabel(640, 360, 2)).toBe('1280 × 720');
  });
});
