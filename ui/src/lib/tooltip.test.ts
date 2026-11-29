import { describe, expect, it } from 'vitest';
import { TIP_GAP, TIP_MARGIN, tipPosition } from './tooltip';

const viewport = { width: 800, height: 600 };
const tip = { width: 100, height: 24 };
const button = (left: number, top: number) => ({ left, top, right: left + 32, bottom: top + 32 });

describe('tooltip placement', () => {
  it('centres under the button', () => {
    expect(tipPosition(button(300, 10), tip, viewport, 'below')).toEqual({ left: 316 - 50, top: 42 + TIP_GAP, side: 'below' });
  });

  it('centres above when asked', () => {
    expect(tipPosition(button(300, 500), tip, viewport, 'above')).toEqual({ left: 266, top: 500 - TIP_GAP - 24, side: 'above' });
  });

  it('stays inside the window at either edge (works the same in RTL: physical coordinates)', () => {
    expect(tipPosition(button(0, 10), tip, viewport, 'below').left).toBe(TIP_MARGIN);
    expect(tipPosition(button(780, 10), tip, viewport, 'below').left).toBe(800 - 100 - TIP_MARGIN);
  });

  it('flips when there is no room on the asked side', () => {
    expect(tipPosition(button(300, 570), tip, viewport, 'below')).toMatchObject({ side: 'above', top: 570 - TIP_GAP - 24 });
    expect(tipPosition(button(300, 2), tip, viewport, 'above')).toMatchObject({ side: 'below', top: 34 + TIP_GAP });
  });
});
