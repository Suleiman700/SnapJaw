import { describe, expect, it } from 'vitest';
import type { Recorded } from './hotkeys';
import { startRecording } from './recorder';

type Mods = { metaKey?: boolean; ctrlKey?: boolean; altKey?: boolean; shiftKey?: boolean };

/** A KeyboardEvent stand-in for Node (no DOM): an Event carrying key fields. */
function key(type: 'keydown' | 'keyup', code: string, k: string, mods: Mods = {}): Event {
  const e = new Event(type, { cancelable: true, bubbles: true });
  Object.assign(e, { code, key: k, metaKey: false, ctrlKey: false, altKey: false, shiftKey: false, ...mods });
  return e;
}

function session(isMac = true) {
  const target = new EventTarget();
  const results: Recorded[] = [];
  const previews: string[] = [];
  const stop = startRecording(target, isMac, { preview: (p) => previews.push(p), result: (r) => results.push(r) });
  return { target, results, previews, stop };
}

describe('recording session (window-level, no focus needed)', () => {
  it('hears keys sent to the window, not only to a focused button', () => {
    // WKWebView does not focus a <button> on click, so key events go to the window/body.
    const s = session();
    const down = key('keydown', 'Digit5', '%', { altKey: true, shiftKey: true });
    s.target.dispatchEvent(down);
    expect(s.results).toEqual([{ kind: 'done', accelerator: 'Alt+Shift+5' }]);
    expect(down.defaultPrevented).toBe(true);
  });

  it('previews modifiers without committing, then commits on the first real key', () => {
    const s = session();
    s.target.dispatchEvent(key('keydown', 'MetaLeft', 'Meta', { metaKey: true }));
    s.target.dispatchEvent(key('keydown', 'ShiftLeft', 'Shift', { metaKey: true, shiftKey: true }));
    expect(s.results).toEqual([]);
    expect(s.previews).toEqual(['⌘', '⇧⌘']);
    s.target.dispatchEvent(key('keyup', 'ShiftLeft', 'Shift', { metaKey: true }));
    expect(s.previews.at(-1)).toBe('⌘');
    s.target.dispatchEvent(key('keydown', 'KeyA', 'a', { metaKey: true }));
    expect(s.results).toEqual([{ kind: 'done', accelerator: 'Super+A' }]);
  });

  it('stops listening after a result and swallows the final keyup', () => {
    const s = session();
    s.target.dispatchEvent(key('keydown', 'Escape', 'Escape'));
    expect(s.results).toEqual([{ kind: 'cancel' }]);
    const up = key('keyup', 'Escape', 'Escape');
    s.target.dispatchEvent(up);
    expect(up.defaultPrevented).toBe(true);
    s.target.dispatchEvent(key('keydown', 'KeyB', 'b', { altKey: true }));
    expect(s.results).toHaveLength(1);
  });

  it('stop() detaches everything', () => {
    const s = session();
    s.stop();
    const down = key('keydown', 'KeyB', 'b', { altKey: true });
    s.target.dispatchEvent(down);
    expect(s.results).toEqual([]);
    expect(down.defaultPrevented).toBe(false);
  });

  it('keeps recording after a reserved combo', () => {
    const s = session();
    s.target.dispatchEvent(key('keydown', 'KeyQ', 'q', { metaKey: true }));
    expect(s.results).toEqual([{ kind: 'reserved', accelerator: 'Super+Q' }]);
    s.target.dispatchEvent(key('keydown', 'KeyS', 'ß', { altKey: true }));
    expect(s.results.at(-1)).toEqual({ kind: 'done', accelerator: 'Alt+S' });
  });
});
