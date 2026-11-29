import { describe, expect, it } from 'vitest';
import type { Box } from './types';
import { eraseSpots, medianColor, ringMedian, ringStrips, textSpots, type PixelSource } from './erase';

type Rgb = [number, number, number];

/** A `width`×`height` image whose pixel at (x, y) is `at(x, y)`; records reads. */
function source(width: number, height: number, at: (x: number, y: number) => Rgb): PixelSource & { reads: Box[] } {
  const reads: Box[] = [];
  return {
    width,
    height,
    reads,
    read(b: Box) {
      reads.push(b);
      expect(b.x >= 0 && b.y >= 0 && b.x + b.width <= width && b.y + b.height <= height).toBe(true);
      const out = new Uint8ClampedArray(b.width * b.height * 4);
      for (let y = 0; y < b.height; y += 1) {
        for (let x = 0; x < b.width; x += 1) {
          const [r, g, bl] = at(b.x + x, b.y + y);
          out.set([r, g, bl, 255], (y * b.width + x) * 4);
        }
      }
      return out;
    },
  };
}

const area = (boxes: Box[]) => boxes.reduce((n, b) => n + b.width * b.height, 0);

describe('ring strips', () => {
  it('surrounds the box with a ring of the given width', () => {
    const strips = ringStrips({ x: 10, y: 10, width: 20, height: 10 }, 3, 100, 100);
    // (26 × 16) − (20 × 10)
    expect(area(strips)).toBe(26 * 16 - 200);
    expect(strips).toContainEqual({ x: 7, y: 7, width: 26, height: 3 });
    expect(strips).toContainEqual({ x: 7, y: 20, width: 26, height: 3 });
  });

  it('rounds fractional boxes outwards', () => {
    const strips = ringStrips({ x: 10.4, y: 10.6, width: 9.2, height: 9 }, 2, 100, 100);
    // Whole box 10..20 × 10..20, ring 8..22.
    expect(area(strips)).toBe(14 * 14 - 100);
  });

  it('is clamped where the box touches the image edges', () => {
    const strips = ringStrips({ x: 0, y: 0, width: 10, height: 10 }, 3, 50, 40);
    expect(area(strips)).toBe(13 * 13 - 100);
    for (const s of strips) expect(s.x >= 0 && s.y >= 0).toBe(true);
    // A box past the far edges keeps only the near sides of the ring.
    const far = ringStrips({ x: 45, y: 35, width: 20, height: 20 }, 3, 50, 40);
    expect(area(far)).toBe(8 * 8 - 5 * 5);
  });

  it('is empty when the box covers the whole image', () => {
    expect(ringStrips({ x: -5, y: -5, width: 100, height: 100 }, 3, 50, 40)).toEqual([]);
  });
});

describe('median colour', () => {
  it('takes the per-channel median', () => {
    const px = (r: number, g: number, b: number) => [r, g, b, 255];
    const data = new Uint8ClampedArray([...px(10, 200, 0), ...px(20, 100, 50), ...px(30, 0, 255)]);
    expect(medianColor([data])).toBe('#146432');
    expect(medianColor([])).toBeNull();
  });
});

describe('ring median', () => {
  const WHITE: Rgb = [255, 255, 255];
  const INK: Rgb = [20, 20, 20];

  it('finds the background around a box on a flat area', () => {
    const src = source(60, 40, () => [240, 241, 242]);
    expect(ringMedian(src, { x: 10, y: 10, width: 20, height: 10 })).toBe('#f0f1f2');
  });

  it('ignores text and edges that touch the ring', () => {
    // White page; dark text runs through the box and out to its left and right
    // (rows 14–16), crossing the ring.
    const src = source(80, 40, (x, y) => (y >= 14 && y <= 16 ? INK : WHITE));
    expect(ringMedian(src, { x: 20, y: 10, width: 30, height: 10 })).toBe('#ffffff');
  });

  it('samples only the part of the ring inside the image', () => {
    // Left of x = 10 is red, the rest blue: a box at the top-left corner only
    // sees its right and bottom ring.
    const src = source(50, 50, (x) => (x < 10 ? [255, 0, 0] : [0, 0, 255]));
    expect(ringMedian(src, { x: 0, y: 0, width: 12, height: 8 })).toBe('#0000ff');
  });

  it('falls back to the box edge when it covers the whole image', () => {
    const src = source(20, 20, (x, y) => (x > 5 && x < 14 && y > 5 && y < 14 ? INK : [9, 8, 7]));
    expect(ringMedian(src, { x: 0, y: 0, width: 20, height: 20 })).toBe('#090807');
  });

  it('reads only the ring, not the whole area', () => {
    const src = source(400, 400, () => WHITE);
    ringMedian(src, { x: 50, y: 50, width: 300, height: 300 });
    expect(area(src.reads)).toBeLessThan(306 * 306 - 300 * 300 + 1);
  });
});

describe('erase text spots', () => {
  const areaBox = { x: 10, y: 10, width: 100, height: 40 };

  it('grows each text box and keeps it inside the area', () => {
    expect(textSpots([{ x: 20, y: 20, width: 30, height: 10 }], areaBox)).toEqual([{ x: 18, y: 18, width: 34, height: 14 }]);
    // Touching the area's corner: grown, then clamped to it.
    expect(textSpots([{ x: 10.5, y: 10.5, width: 5, height: 5 }], areaBox)).toEqual([{ x: 10, y: 10, width: 8, height: 8 }]);
    // Outside the area, or empty: dropped.
    expect(textSpots([{ x: 300, y: 300, width: 5, height: 5 }], areaBox)).toEqual([]);
    expect(textSpots([{ x: 20, y: 20, width: 0, height: 5 }], areaBox)).toEqual([{ x: 18, y: 18, width: 4, height: 9 }]);
    expect(textSpots([{ x: 20, y: 20, width: Number.NaN, height: 5 }], areaBox)).toEqual([]);
  });

  it('fills each spot with its own surrounding colour', () => {
    // Left half yellow, right half grey; a word on each side.
    const src = source(120, 60, (x) => (x < 60 ? [255, 255, 0] : [128, 128, 128]));
    const spots = eraseSpots(src, [{ x: 20, y: 20, width: 20, height: 8 }, { x: 80, y: 20, width: 20, height: 8 }], areaBox);
    expect(spots.map((s) => s.color)).toEqual(['#ffff00', '#808080']);
    expect(spots[0]).toMatchObject({ x: 18, y: 18, width: 24, height: 12 });
  });
});
