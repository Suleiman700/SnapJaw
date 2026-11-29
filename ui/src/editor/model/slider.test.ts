import { describe, expect, it } from 'vitest';
import { BLUR_RANGE, FONT_RANGE, PIXEL_RANGE, WIDTH_RANGE, fromSlider, SLIDER_STEPS, stepValue, strengthRange, toSlider } from './slider';

describe('size slider', () => {
  it('covers the documented ranges', () => {
    expect(WIDTH_RANGE).toEqual({ min: 1, max: 64 });
    expect(FONT_RANGE).toEqual({ min: 10, max: 96 });
  });

  it('maps both ends and round-trips every value', () => {
    expect(fromSlider(0, WIDTH_RANGE)).toBe(1);
    expect(fromSlider(SLIDER_STEPS, WIDTH_RANGE)).toBe(64);
    expect(toSlider(1, WIDTH_RANGE)).toBe(0);
    expect(toSlider(64, WIDTH_RANGE)).toBe(SLIDER_STEPS);
    for (let v = 1; v <= 64; v += 1) expect(fromSlider(toSlider(v, WIDTH_RANGE), WIDTH_RANGE)).toBe(v);
    for (let v = 10; v <= 96; v += 1) expect(fromSlider(toSlider(v, FONT_RANGE), FONT_RANGE)).toBe(v);
  });

  it('gives thin strokes more of the track', () => {
    // The first quarter of the track reaches far less than a quarter of the range.
    expect(fromSlider(SLIDER_STEPS / 4, WIDTH_RANGE)).toBeLessThan(8);
    expect(fromSlider(SLIDER_STEPS / 2, WIDTH_RANGE)).toBeLessThan(32);
  });

  it('clamps out-of-range values', () => {
    expect(toSlider(500, WIDTH_RANGE)).toBe(SLIDER_STEPS);
    expect(toSlider(-3, WIDTH_RANGE)).toBe(0);
    expect(fromSlider(-10, FONT_RANGE)).toBe(10);
  });

  it('steps finely when thin and coarsely when thick, reversibly', () => {
    expect(stepValue(3, 1, WIDTH_RANGE)).toBe(4);
    expect(stepValue(8, 1, WIDTH_RANGE)).toBe(10);
    expect(stepValue(10, -1, WIDTH_RANGE)).toBe(8);
    expect(stepValue(8, -1, WIDTH_RANGE)).toBe(7);
    expect(stepValue(16, 1, WIDTH_RANGE)).toBe(20);
    expect(stepValue(20, -1, WIDTH_RANGE)).toBe(16);
    expect(stepValue(32, 1, WIDTH_RANGE)).toBe(40);
    for (let v = 1; v < 64; v += 1) {
      const up = stepValue(v, 1, WIDTH_RANGE);
      expect(up).toBeGreaterThan(v);
      expect(stepValue(up, -1, WIDTH_RANGE)).toBeLessThanOrEqual(v);
    }
  });

  it('stops at the ends and snaps odd values onto the range', () => {
    expect(stepValue(64, 1, WIDTH_RANGE)).toBe(64);
    expect(stepValue(60, 1, WIDTH_RANGE)).toBe(64);
    expect(stepValue(1, -1, WIDTH_RANGE)).toBe(1);
    expect(stepValue(200, -1, WIDTH_RANGE)).toBe(64);
    expect(stepValue(10, -1, FONT_RANGE)).toBe(10);
  });

  it('covers effect strengths at native resolution', () => {
    expect(PIXEL_RANGE).toEqual({ min: 4, max: 64 });
    expect(BLUR_RANGE).toEqual({ min: 2, max: 48 });
    expect(strengthRange('pixelate')).toBe(PIXEL_RANGE);
    expect(strengthRange('blur')).toBe(BLUR_RANGE);
    for (const r of [PIXEL_RANGE, BLUR_RANGE]) {
      expect(fromSlider(0, r)).toBe(r.min);
      expect(fromSlider(SLIDER_STEPS, r)).toBe(r.max);
      for (let v = r.min; v <= r.max; v += 1) expect(fromSlider(toSlider(v, r), r)).toBe(v);
    }
  });

  it('steps effect strengths with growing steps and stops at the ends', () => {
    expect(stepValue(4, -1, PIXEL_RANGE)).toBe(4);
    expect(stepValue(4, 1, PIXEL_RANGE)).toBe(5);
    expect(stepValue(8, 1, PIXEL_RANGE)).toBe(10);
    expect(stepValue(10, -1, PIXEL_RANGE)).toBe(8);
    expect(stepValue(16, 1, PIXEL_RANGE)).toBe(20);
    expect(stepValue(60, 1, PIXEL_RANGE)).toBe(64);
    expect(stepValue(64, 1, PIXEL_RANGE)).toBe(64);
    expect(stepValue(2, -1, BLUR_RANGE)).toBe(2);
    expect(stepValue(48, 1, BLUR_RANGE)).toBe(48);
    // An old, coarser value snaps into the range.
    expect(stepValue(256, -1, PIXEL_RANGE)).toBe(64);
  });
});
