import { describe, expect, it } from 'vitest';
import { defaultStyle, layoutText, toHex } from './style';

describe('style', () => {
  it('scales defaults with screen density', () => {
    expect(defaultStyle(1)).toMatchObject({ width: 3, fontSize: 20, fill: false, effect: 'pixelate', blurRadius: 8, pixelSize: 8, eraseFill: null });
    expect(defaultStyle(2)).toMatchObject({ blurRadius: 16, pixelSize: 16 });
    expect(defaultStyle(2)).toMatchObject({ width: 6, fontSize: 40 });
    expect(defaultStyle(9).width).toBe(12);
  });

  it('lays out multi-line text', () => {
    const lay = layoutText('ab\nabcd', 20, (line) => line.length * 10);
    expect(lay).toEqual({ lines: ['ab', 'abcd'], width: 40, height: 50, lineHeight: 25 });
  });

  it('formats colours as hex', () => {
    expect(toHex(255, 0, 16)).toBe('#ff0010');
  });
});
