import { describe, expect, it } from 'vitest';
import { constrain, formatColor, imagePixel, measure, otherFormat, rulerLabels } from './tools';

describe('colour picker', () => {
  it('formats like the Rust side', () => {
    expect(formatColor({ r: 31, g: 111, b: 235 }, 'hex')).toBe('#1F6FEB');
    expect(formatColor({ r: 0, g: 0, b: 0 }, 'hex')).toBe('#000000');
    expect(formatColor({ r: 31, g: 111, b: 235 }, 'rgb')).toBe('rgb(31, 111, 235)');
    expect(otherFormat('hex')).toBe('rgb');
    expect(otherFormat('rgb')).toBe('hex');
  });

  it('maps CSS points to clamped image pixels', () => {
    expect(imagePixel({ x: 10.6, y: 3.2 }, 2, 100, 100)).toEqual({ x: 21, y: 6 });
    expect(imagePixel({ x: -4, y: 500 }, 2, 100, 100)).toEqual({ x: 0, y: 99 });
  });
});

describe('ruler', () => {
  it('measures box and line', () => {
    expect(measure({ x: 0, y: 0 }, { x: 30, y: -40 }, 1)).toEqual({ width: 30, height: 40, length: 50 });
    expect(measure({ x: 0, y: 0 }, { x: 30, y: 40 }, 2).length).toBe(100);
  });

  it('constrains with shift', () => {
    const a = { x: 10, y: 10 };
    expect(constrain(a, { x: 50, y: 20 }, true)).toEqual({ x: 50, y: 10 });
    expect(constrain(a, { x: 12, y: 60 }, true)).toEqual({ x: 10, y: 60 });
    expect(constrain(a, { x: 12, y: 60 }, false)).toEqual({ x: 12, y: 60 });
  });

  it('labels pixels everywhere and points on macOS', () => {
    const a = { x: 0, y: 0 };
    const b = { x: 30, y: 40 };
    expect(rulerLabels(a, b, 2, 'points')).toEqual(['60 × 80 px · 100 px', '30 × 40 pt · 50 pt']);
    expect(rulerLabels(a, b, 1.5, 'physical')).toEqual(['45 × 60 px · 75 px']);
  });
});
