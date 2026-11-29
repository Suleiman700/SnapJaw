import { describe, expect, it } from 'vitest';
import type { Shape, Style } from './types';
import { addShape, emptyDoc, findShape } from './shapes';
import { IDLE, begin, draftOutline, drag, end, preview, snap45, square, textEraseArea } from './tools';

const style: Style = { color: '#e5484d', width: 4, fontSize: 20, fill: false, effect: 'pixelate', blurRadius: 8, pixelSize: 8, eraseFill: null, arrow: 'fat' };
const rect: Shape = { id: 's1', kind: 'rect', box: { x: 10, y: 10, width: 40, height: 40 }, color: '#000', width: 4, fill: true };

describe('gestures', () => {
  it('draws arrows with the chosen head', () => {
    const g = drag(begin(emptyDoc(100, 100), 'arrow', style, { x: 10, y: 10 }, null, 2).gesture, { x: 60, y: 60 }, false);
    expect(end(emptyDoc(100, 100), g)!.doc.shapes[0]).toMatchObject({ kind: 'arrow', head: 'fat' });
  });

  it('draws a rectangle and drops tiny drafts', () => {
    const doc = emptyDoc(200, 200);
    const b = begin(doc, 'rect', style, { x: 10, y: 10 }, null, 2);
    const g = drag(b.gesture, { x: 60, y: 30 }, false);
    expect(preview(doc, g).shapes).toHaveLength(1);
    const done = end(doc, g)!;
    expect(done.doc.shapes[0]).toMatchObject({ kind: 'rect', box: { x: 10, y: 10, width: 50, height: 20 }, color: '#e5484d' });
    expect(done.selected).toBe('s1');
    const tiny = drag(begin(doc, 'rect', style, { x: 10, y: 10 }, null, 2).gesture, { x: 11, y: 11 }, false);
    expect(end(doc, tiny)).toBeNull();
  });

  it('shift keeps squares and 45° lines', () => {
    expect(square({ x: 0, y: 0 }, { x: 30, y: -10 })).toEqual({ x: 30, y: -30 });
    const p = snap45({ x: 0, y: 0 }, { x: 100, y: 90 });
    expect(p.x).toBeCloseTo(p.y);
    const doc = emptyDoc(200, 200);
    const g = drag(begin(doc, 'line', style, { x: 0, y: 0 }, null, 2).gesture, { x: 100, y: 3 }, true);
    expect(end(doc, g)!.doc.shapes[0]).toMatchObject({ b: { y: 0 } });
  });

  it('pen collects points; highlighter is wider', () => {
    const doc = emptyDoc(200, 200);
    let g = begin(doc, 'highlighter', style, { x: 0, y: 0 }, null, 2).gesture;
    g = drag(g, { x: 5, y: 5 }, false);
    g = drag(g, { x: 9, y: 2 }, false);
    const shape = end(doc, g)!.doc.shapes[0];
    expect(shape).toMatchObject({ kind: 'highlighter', width: 20 });
    expect(shape.kind === 'highlighter' && shape.points).toHaveLength(3);
  });

  it('select moves the shape under the pointer and resizes by handles', () => {
    const doc = addShape(emptyDoc(200, 200), rect);
    const moving = begin(doc, 'select', style, { x: 20, y: 20 }, null, 2);
    expect(moving.selected).toBe('s1');
    const moved = end(doc, drag(moving.gesture, { x: 30, y: 25 }, false))!;
    expect(findShape(moved.doc, 's1')).toMatchObject({ box: { x: 20, y: 15 } });

    const resizing = begin(doc, 'select', style, { x: 50, y: 50 }, 's1', 2);
    expect(resizing.gesture.kind).toBe('resize');
    const resized = end(doc, drag(resizing.gesture, { x: 90, y: 70 }, false))!;
    expect(findShape(resized.doc, 's1')).toMatchObject({ box: { width: 80, height: 60 } });

    expect(begin(doc, 'select', style, { x: 150, y: 150 }, 's1', 2)).toEqual({ gesture: IDLE, selected: null });
    expect(end(doc, moving.gesture)).toBeNull(); // a click without moving changes nothing
  });

  it('step badges are placed when the press ends (tails: steptail.test.ts)', () => {
    const doc = emptyDoc(100, 100);
    const r = begin(doc, 'step', style, { x: 40, y: 40 }, null, 2);
    expect(r.gesture.kind).toBe('create');
    expect(end(doc, r.gesture)!.doc.shapes[0]).toMatchObject({ kind: 'step', at: { x: 40, y: 40 }, radius: 15 });
  });

  it('the effects tool draws the chosen effect at its strength', () => {
    const doc = emptyDoc(200, 200);
    const draw = (s: Style) => end(doc, drag(begin(doc, 'blur', s, { x: 10, y: 10 }, null, 2).gesture, { x: 60, y: 40 }, false))!.doc.shapes[0];
    const box = { x: 10, y: 10, width: 50, height: 30 };
    expect(draw({ ...style, effect: 'pixelate', pixelSize: 12 })).toEqual({ id: 's1', kind: 'blur', box, mode: 'pixelate', block: 12 });
    expect(draw({ ...style, effect: 'blur', blurRadius: 20 })).toEqual({ id: 's1', kind: 'blur', box, mode: 'blur', block: 20 });
    expect(draw({ ...style, effect: 'erase' })).toEqual({ id: 's1', kind: 'erase', box, color: null });
    expect(draw({ ...style, effect: 'erase', eraseFill: '#123456' })).toEqual({ id: 's1', kind: 'erase', box, color: '#123456' });
  });

  it('erase text is not added on release: the editor finds the text first', () => {
    const doc = emptyDoc(200, 200);
    const s = { ...style, effect: 'eraseText' as const };
    const g = drag(begin(doc, 'blur', s, { x: 10, y: 10 }, null, 2).gesture, { x: 60, y: 40 }, false);
    expect(draftOutline(g)).toEqual({ x: 10, y: 10, width: 50, height: 30 });
    expect(end(doc, g)).toBeNull();
    expect(textEraseArea(g)).toEqual({ x: 10, y: 10, width: 50, height: 30 });
    const tiny = drag(begin(doc, 'blur', s, { x: 10, y: 10 }, null, 2).gesture, { x: 11, y: 11 }, false);
    expect(textEraseArea(tiny)).toBeNull();
    const pixelate = drag(begin(doc, 'blur', style, { x: 10, y: 10 }, null, 2).gesture, { x: 60, y: 40 }, false);
    expect(textEraseArea(pixelate)).toBeNull();
  });

  it('blur and spotlight drafts show their area while dragging', () => {
    const doc = emptyDoc(200, 200);
    for (const tool of ['blur', 'spotlight'] as const) {
      const g = drag(begin(doc, tool, style, { x: 10, y: 10 }, null, 2).gesture, { x: 60, y: 40 }, false);
      expect(draftOutline(g)).toEqual({ x: 10, y: 10, width: 50, height: 30 });
      expect(preview(doc, g).shapes[0].kind).toBe(tool);
    }
    const rectDraft = drag(begin(doc, 'rect', style, { x: 10, y: 10 }, null, 2).gesture, { x: 60, y: 40 }, false);
    expect(draftOutline(rectDraft)).toBeNull();
    expect(draftOutline(IDLE)).toBeNull();
  });

  it('crop drags set the document crop', () => {
    const doc = emptyDoc(100, 100);
    const g = drag(begin(doc, 'crop', style, { x: 10, y: 10 }, null, 2).gesture, { x: 60.4, y: 200 }, false);
    expect(end(doc, g)!.doc.crop).toEqual({ x: 10, y: 10, width: 50, height: 90 });
  });

  it('a drawing tool pressed on an existing shape grabs it instead of drawing', () => {
    const doc = addShape(emptyDoc(200, 200), rect);
    for (const tool of ['arrow', 'rect', 'ellipse', 'line', 'pen', 'step'] as const) {
      const r = begin(doc, tool, style, { x: 20, y: 20 }, null, 2);
      expect(r.selected).toBe('s1');
      expect(r.doc).toBeUndefined();
      expect(r.gesture.kind).toBe('move');
      const moved = end(doc, drag(r.gesture, { x: 30, y: 25 }, false))!;
      expect(moved.doc.shapes).toHaveLength(1);
      expect(findShape(moved.doc, 's1')).toMatchObject({ box: { x: 20, y: 15 } });
    }
  });

  it('a drawing tool pressed on a handle of the selected shape resizes it', () => {
    const doc = addShape(emptyDoc(200, 200), rect);
    const r = begin(doc, 'arrow', style, { x: 50, y: 50 }, 's1', 2);
    expect(r.gesture.kind).toBe('resize');
    const resized = end(doc, drag(r.gesture, { x: 90, y: 70 }, false))!;
    expect(findShape(resized.doc, 's1')).toMatchObject({ box: { width: 80, height: 60 } });
  });

  it('a drawing tool pressed on empty canvas draws and deselects', () => {
    const doc = addShape(emptyDoc(200, 200), rect);
    const r = begin(doc, 'arrow', style, { x: 150, y: 150 }, 's1', 2);
    expect(r.selected).toBeNull();
    expect(r.gesture.kind).toBe('create');
  });

  it('the text tool opens its box on release, editing a text shape it was pressed on', () => {
    const label: Shape = { id: 's1', kind: 'text', box: { x: 10, y: 10, width: 50, height: 20 }, text: 'hi', color: '#000', fontSize: 16 };
    const doc = addShape(emptyDoc(200, 200), label);
    expect(begin(doc, 'text', style, { x: 100, y: 120 }, null, 2).gesture).toEqual({ kind: 'text', at: { x: 100, y: 120 }, edit: null });
    expect(begin(doc, 'text', style, { x: 20, y: 15 }, null, 2).gesture).toEqual({ kind: 'text', at: { x: 20, y: 15 }, edit: 's1' });
    // The press itself changes nothing; the editor opens the box on pointer-up.
    const g = begin(doc, 'text', style, { x: 100, y: 120 }, null, 2).gesture;
    expect(drag(g, { x: 101, y: 121 }, false)).toBe(g);
    expect(end(doc, g)).toBeNull();
    expect(preview(doc, g)).toBe(doc);
  });
});
