import { describe, expect, it } from 'vitest';
import { LOUPE_CELLS, LOUPE_ZOOM, LOUPE_OFFSET, colorValue, loupeCells, loupePlacement } from './picker';

describe('editor colour picker', () => {
  it('copies the colour in the chosen format', () => {
    expect(colorValue('#1f6feb', 'hex')).toBe('#1F6FEB');
    expect(colorValue('#1f6feb', 'rgb')).toBe('rgb(31, 111, 235)');
    expect(colorValue('not a colour', 'hex')).toBeNull();
  });

  it('enlarges the pixels around the pointer, the pointed pixel in the middle', () => {
    const half = Math.floor(LOUPE_CELLS / 2);
    expect(loupeCells({ x: 10.7, y: 3.2 })).toEqual({ sx: 10 - half, sy: 3 - half, cells: LOUPE_CELLS });
    expect(LOUPE_CELLS % 2).toBe(1);
  });

  it('sits beside the pointer and flips away from the stage edges', () => {
    const size = LOUPE_CELLS * LOUPE_ZOOM;
    const stage = { width: 800, height: 600 };
    expect(loupePlacement({ x: 100, y: 100 }, size, stage)).toEqual({ left: 100 + LOUPE_OFFSET, top: 100 + LOUPE_OFFSET });
    expect(loupePlacement({ x: 790, y: 590 }, size, stage)).toEqual({ left: 790 - LOUPE_OFFSET - size, top: 590 - LOUPE_OFFSET - size });
  });
});
