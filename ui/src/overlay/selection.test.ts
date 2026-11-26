import { describe, expect, it } from 'vitest';
import { confirm, initial, move, press, release, visible } from './selection';

const p = (x: number, y: number) => ({ x, y });

describe('single selection', () => {
  it('finishes on release', () => {
    let s = press(initial(false), p(10, 10), false);
    s = move(s, p(50, 40));
    expect(visible(s)).toEqual([{ x: 10, y: 10, width: 40, height: 30 }]);
    const step = release(s);
    expect(step.done).toEqual([{ x: 10, y: 10, width: 40, height: 30 }]);
  });

  it('ignores clicks and shift without multi-capture', () => {
    const click = release(press(initial(false), p(5, 5), false));
    expect(click.done).toBeNull();
    const shifted = release(move(press(initial(false), p(0, 0), true), p(20, 20)));
    expect(shifted.done).toHaveLength(1);
  });
});

describe('multi-capture', () => {
  it('every drag adds an area and nothing finishes until Enter', () => {
    let s = initial(true);
    let step = release(move(press(s, p(0, 0), false), p(10, 10)));
    expect(step.done).toBeNull();
    s = step.state;
    step = release(move(press(s, p(20, 0), true), p(30, 10)));
    expect(step.done).toBeNull();
    s = step.state;
    step = release(move(press(s, p(40, 0), false), p(50, 10)));
    expect(step.done).toBeNull();
    expect(step.state.areas).toHaveLength(3);
    expect(confirm(step.state)).toHaveLength(3);
  });

  it('click removes an area and Enter finishes', () => {
    let s = initial(true);
    s = release(move(press(s, p(0, 0), false), p(10, 10))).state;
    s = release(move(press(s, p(20, 0), false), p(30, 10))).state;
    s = release(press(s, p(5, 5), false)).state;
    expect(s.areas).toEqual([{ x: 20, y: 0, width: 10, height: 10 }]);
    expect(confirm(s)).toEqual([{ x: 20, y: 0, width: 10, height: 10 }]);
    expect(confirm(initial(true))).toBeNull();
  });
});
