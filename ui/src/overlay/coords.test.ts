import { describe, expect, it } from 'vitest';
import { contains, cssToDesktop, desktopRectToCss, hit, rectFromPoints, unitsPerCss } from './coords';

describe('coords', () => {
  it('uses points on macOS and physical pixels elsewhere', () => {
    expect(unitsPerCss('points', 2)).toBe(1);
    expect(unitsPerCss('physical', 1.5)).toBe(1.5);
  });

  it('maps CSS pixels to desktop units and back', () => {
    const f = { originX: -1920, originY: 0, unitsPerCss: 1.5 };
    expect(cssToDesktop(f, 100, 10)).toEqual({ x: -1770, y: 15 });
    expect(desktopRectToCss(f, { x: -1770, y: 15, width: 300, height: 150 })).toEqual({
      x: 100,
      y: 10,
      width: 200,
      height: 100,
    });
  });

  it('normalises drags in any direction', () => {
    expect(rectFromPoints({ x: 30, y: 40 }, { x: 10, y: 5 })).toEqual({ x: 10, y: 5, width: 20, height: 35 });
  });

  it('hit-tests front to back, half-open', () => {
    const rects = [
      { id: 2, x: 50, y: 50, width: 100, height: 100 },
      { id: 1, x: 0, y: 0, width: 100, height: 100 },
    ];
    expect(hit(rects, { x: 60, y: 60 })?.id).toBe(2);
    expect(hit(rects, { x: 10, y: 10 })?.id).toBe(1);
    expect(hit(rects, { x: 500, y: 500 })).toBeUndefined();
    expect(contains(rects[1], { x: 100, y: 5 })).toBe(false);
  });
});
