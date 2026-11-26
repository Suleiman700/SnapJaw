import { describe, expect, it } from 'vitest';
import { defaultStyle, fontOptions, layoutText, toHex, widthOptions } from './style';

describe('style', () => {
  it('scales defaults with screen density', () => {
    expect(defaultStyle(1)).toMatchObject({ width: 3, fontSize: 20, fill: false, blurMode: 'pixelate' });
    expect(defaultStyle(2)).toMatchObject({ width: 6, fontSize: 40 });
    expect(defaultStyle(9).width).toBe(12);
    expect(widthOptions(2)).toEqual([2, 4, 6, 10, 16]);
    expect(fontOptions(1)).toEqual([14, 20, 28, 40, 56]);
  });

  it('lays out multi-line text', () => {
    const lay = layoutText('ab\nabcd', 20, (line) => line.length * 10);
    expect(lay).toEqual({ lines: ['ab', 'abcd'], width: 40, height: 50, lineHeight: 25 });
  });

  it('formats colours as hex', () => {
    expect(toHex(255, 0, 16)).toBe('#ff0010');
  });
});
