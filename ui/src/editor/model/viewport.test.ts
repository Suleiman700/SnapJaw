import { describe, expect, it } from 'vitest';
import { MAX_ZOOM, centered, fit, panBy, toImage, toScreen, zoomAt } from './viewport';

describe('viewport', () => {
  it('fits and centres, never above maxZoom', () => {
    const v = fit(2000, 1000, 1048, 1048, 1);
    expect(v.zoom).toBeCloseTo(0.5);
    expect(v.panX).toBeCloseTo(24);
    expect(v.panY).toBeCloseTo(274);
    expect(fit(100, 100, 1000, 1000, 0.5).zoom).toBe(0.5);
  });

  it('maps both ways', () => {
    const v = { zoom: 2, panX: 10, panY: -20 };
    expect(toScreen(v, 5, 5)).toEqual({ x: 20, y: -10 });
    expect(toImage(v, 20, -10)).toEqual({ x: 5, y: 5 });
  });

  it('zooms around the cursor and clamps', () => {
    const v = { zoom: 1, panX: 0, panY: 0 };
    const z = zoomAt(v, 2, 100, 50);
    expect(toImage(z, 100, 50)).toEqual(toImage(v, 100, 50));
    expect(z.zoom).toBe(2);
    expect(zoomAt({ zoom: MAX_ZOOM, panX: 0, panY: 0 }, 2, 0, 0).zoom).toBe(MAX_ZOOM);
  });

  it('centres at a given zoom and pans', () => {
    expect(centered(1, 100, 50, 300, 150)).toEqual({ zoom: 1, panX: 100, panY: 50 });
    expect(panBy({ zoom: 1, panX: 1, panY: 2 }, 3, 4)).toEqual({ zoom: 1, panX: 4, panY: 6 });
  });
});
