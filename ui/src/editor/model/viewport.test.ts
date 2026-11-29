import { describe, expect, it } from 'vitest';
import { MAX_ZOOM, centerBox, fitBox, panBy, toImage, toScreen, zoomAt } from './viewport';

describe('viewport', () => {
  it('fits and centres, never above maxZoom', () => {
    const v = fitBox({ x: 0, y: 0, width: 2000, height: 1000 }, 1048, 1048, 1);
    expect(v.zoom).toBeCloseTo(0.5);
    expect(v.panX).toBeCloseTo(24);
    expect(v.panY).toBeCloseTo(274);
    expect(fitBox({ x: 0, y: 0, width: 100, height: 100 }, 1000, 1000, 0.5).zoom).toBe(0.5);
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
    expect(centerBox(1, { x: 0, y: 0, width: 100, height: 50 }, 300, 150)).toEqual({ zoom: 1, panX: 100, panY: 50 });
    expect(panBy({ zoom: 1, panX: 1, panY: 2 }, 3, 4)).toEqual({ zoom: 1, panX: 4, panY: 6 });
  });

  it('fits and centres a canvas that reaches outside the image', () => {
    const box = { x: -100, y: -50, width: 400, height: 200 };
    const v = fitBox(box, 848, 448, 1);
    expect(v.zoom).toBe(1);
    const tl = toScreen(v, box.x, box.y);
    const br = toScreen(v, box.x + box.width, box.y + box.height);
    expect((tl.x + br.x) / 2).toBeCloseTo(424);
    expect((tl.y + br.y) / 2).toBeCloseTo(224);
    const c = centerBox(2, box, 1000, 500);
    expect(toScreen(c, 100, 50)).toEqual({ x: 500, y: 250 });
  });

  it('can keep room for floating controls', () => {
    const v = fitBox({ x: 0, y: 0, width: 100, height: 100 }, 300, 300, 1, { top: 60, side: 20 });
    expect(toScreen(v, 0, 0).y).toBeGreaterThanOrEqual(60);
  });
});
