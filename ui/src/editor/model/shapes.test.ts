import { describe, expect, it } from 'vitest';
import type { Shape } from './types';
import {
  addShape,
  applyStyle,
  bounds,
  boxFromPoints,
  clampBox,
  emptyDoc,
  handlePoints,
  isEmpty,
  nextId,
  parseDoc,
  removeShape,
  resize,
  serialize,
  stepNumber,
  styleFrom,
  translate,
} from './shapes';

const rect: Shape = { id: 's1', kind: 'rect', box: { x: 10, y: 10, width: 20, height: 10 }, color: '#f00', width: 4, fill: false };
const arrow: Shape = { id: 's2', kind: 'arrow', a: { x: 0, y: 0 }, b: { x: 30, y: 40 }, color: '#f00', width: 2 };
const pen: Shape = { id: 's3', kind: 'pen', points: [{ x: 5, y: 5 }, { x: 15, y: 25 }], color: '#000', width: 2 };
const step = (id: string): Shape => ({ id, kind: 'step', at: { x: 50, y: 50 }, color: '#f00', radius: 12 });

describe('shapes', () => {
  it('normalises boxes from any drag direction', () => {
    expect(boxFromPoints({ x: 30, y: 40 }, { x: 10, y: 5 })).toEqual({ x: 10, y: 5, width: 20, height: 35 });
  });

  it('bounds include stroke width', () => {
    expect(bounds(rect)).toEqual({ x: 10, y: 10, width: 20, height: 10 });
    expect(bounds(pen)).toEqual({ x: 4, y: 4, width: 12, height: 22 });
    expect(bounds(step('s9'))).toEqual({ x: 38, y: 38, width: 24, height: 24 });
  });

  it('translates every kind', () => {
    expect(translate(rect, 5, -5)).toMatchObject({ box: { x: 15, y: 5 } });
    expect(translate(arrow, 1, 1)).toMatchObject({ a: { x: 1, y: 1 }, b: { x: 31, y: 41 } });
    expect(translate(pen, 0, 10)).toMatchObject({ points: [{ x: 5, y: 15 }, { x: 15, y: 35 }] });
    expect(translate(step('s4'), 2, 3)).toMatchObject({ at: { x: 52, y: 53 } });
  });

  it('resizes boxes from any handle and segments from their ends', () => {
    expect(resize(rect, 'se', { x: 50, y: 40 })).toMatchObject({ box: { x: 10, y: 10, width: 40, height: 30 } });
    expect(resize(rect, 'nw', { x: 40, y: 30 })).toMatchObject({ box: { x: 30, y: 20, width: 10, height: 10 } });
    expect(resize(rect, 'e', { x: 0, y: 999 })).toMatchObject({ box: { x: 0, y: 10, width: 10, height: 10 } });
    expect(resize(arrow, 'b', { x: 9, y: 9 })).toMatchObject({ b: { x: 9, y: 9 } });
    expect(handlePoints(rect)).toHaveLength(8);
    expect(handlePoints(arrow).map((h) => h.handle)).toEqual(['a', 'b']);
    expect(handlePoints(pen)).toEqual([]);
  });

  it('numbers steps by their order, closing gaps after a delete', () => {
    let doc = emptyDoc(100, 100);
    doc = addShape(doc, step('s1'));
    doc = addShape(doc, rect);
    doc = addShape(doc, step('s3'));
    doc = addShape(doc, step('s4'));
    expect([stepNumber(doc, 's1'), stepNumber(doc, 's3'), stepNumber(doc, 's4')]).toEqual([1, 2, 3]);
    doc = removeShape(doc, 's3');
    expect(stepNumber(doc, 's4')).toBe(2);
    expect(nextId(doc)).toBe('s5');
  });

  it('clamps a box to an area and rounds it', () => {
    const area = { x: 0, y: 0, width: 100, height: 50 };
    expect(clampBox({ x: -10.4, y: 20.6, width: 50, height: 100 }, area)).toEqual({ x: 0, y: 21, width: 40, height: 29 });
    expect(clampBox({ x: 200, y: 0, width: 10, height: 10 }, area)).toBeNull();
    const doc = emptyDoc(100, 50);
    expect(isEmpty(doc)).toBe(true);
    expect(isEmpty({ ...doc, crop: { x: 10, y: 10, width: 20, height: 20 } })).toBe(false);
    expect(isEmpty({ ...doc, padding: 8 })).toBe(false);
    expect(isEmpty({ ...doc, background: '#ffffff' })).toBe(false);
  });

  it('starts with a transparent, unpadded canvas', () => {
    expect(emptyDoc(10, 10)).toMatchObject({ background: null, padding: 0 });
  });

  it('loads documents saved before the canvas settings existed', () => {
    const old = JSON.stringify({ version: 1, width: 100, height: 50, shapes: [rect, arrow], crop: null });
    expect(parseDoc(old, 100, 50)).toEqual({ ...addShape(addShape(emptyDoc(100, 50), rect), arrow) });
    expect(parseDoc(old, 100, 50)).toMatchObject({ background: null, padding: 0 });
  });

  it('keeps valid canvas settings and drops broken ones', () => {
    const doc = { ...emptyDoc(100, 50), background: '#112233', padding: 40 };
    expect(parseDoc(serialize(doc), 100, 50)).toEqual(doc);
    const broken = JSON.stringify({ ...doc, background: 'url(evil)', padding: 'lots' });
    expect(parseDoc(broken, 100, 50)).toMatchObject({ background: null, padding: 0 });
    expect(parseDoc(JSON.stringify({ ...doc, padding: 5000 }), 100, 50).padding).toBe(200);
  });

  it('round-trips through JSON and rejects mismatched documents', () => {
    const doc = addShape(addShape(emptyDoc(100, 50), rect), arrow);
    expect(parseDoc(serialize(doc), 100, 50)).toEqual(doc);
    expect(parseDoc(serialize(doc), 200, 50)).toEqual(emptyDoc(200, 50));
    expect(parseDoc('{nope', 100, 50)).toEqual(emptyDoc(100, 50));
    expect(parseDoc(null, 100, 50)).toEqual(emptyDoc(100, 50));
    const junk = JSON.stringify({ ...doc, shapes: [rect, { id: 'x', kind: 'teleport' }, 42] });
    expect(parseDoc(junk, 100, 50).shapes).toEqual([rect]);
  });

  it('applies style changes that fit the shape', () => {
    expect(applyStyle(rect, { color: '#00f', fill: true, fontSize: 99 })).toMatchObject({ color: '#00f', fill: true, width: 4 });
    expect(applyStyle(arrow, { width: 8 })).toMatchObject({ width: 8 });
    expect(applyStyle(step('s1'), { fontSize: 40 })).toMatchObject({ radius: 30 });
    const blur: Shape = { id: 'b', kind: 'blur', box: { x: 0, y: 0, width: 5, height: 5 }, mode: 'pixelate', block: 12 };
    expect(applyStyle(blur, { effect: 'blur', color: '#fff' })).toEqual({ ...blur, mode: 'blur' });
  });

  it('loads blur areas from before effect strength with a sensible one', () => {
    const box = { x: 0, y: 0, width: 5, height: 5 };
    const old = JSON.stringify({
      ...emptyDoc(100, 50),
      shapes: [
        { id: 'a', kind: 'blur', box, mode: 'pixelate', block: 12 },
        { id: 'b', kind: 'blur', box, mode: 'pixelate', block: 256 },
        { id: 'c', kind: 'blur', box, mode: 'blur' },
        { id: 'd', kind: 'blur', box, mode: 'swirl', block: 'x' },
        { id: 'e', kind: 'blur', box, mode: 'pixelate', block: 1 },
      ],
    });
    expect(parseDoc(old, 100, 50).shapes).toEqual([
      { id: 'a', kind: 'blur', box, mode: 'pixelate', block: 12 },
      { id: 'b', kind: 'blur', box, mode: 'pixelate', block: 64 },
      { id: 'c', kind: 'blur', box, mode: 'blur', block: 8 },
      { id: 'd', kind: 'blur', box, mode: 'pixelate', block: 8 },
      { id: 'e', kind: 'blur', box, mode: 'pixelate', block: 4 },
    ]);
  });

  it('round-trips erase areas and keeps only valid text spots', () => {
    const box = { x: 0, y: 0, width: 50, height: 20 };
    const erase: Shape = { id: 'e1', kind: 'erase', box, color: null };
    const custom: Shape = { id: 'e2', kind: 'erase', box, color: '#aabbcc' };
    const spots = [{ x: 1, y: 2, width: 10, height: 5, color: '#ffffff' }];
    const text: Shape = { id: 'e3', kind: 'erasetext', box, spots };
    const doc = [erase, custom, text].reduce(addShape, emptyDoc(100, 50));
    expect(parseDoc(serialize(doc), 100, 50)).toEqual(doc);
    const broken = JSON.stringify({
      ...emptyDoc(100, 50),
      shapes: [
        { id: 'x1', kind: 'erase', box, color: 'red' },
        { id: 'x2', kind: 'erase', box },
        { id: 'x3', kind: 'erasetext', box, spots: [...spots, { x: 1, y: 1, width: 'w', height: 1, color: '#000000' }, { x: 1, y: 1, width: 1, height: 1, color: 'bad' }] },
        { id: 'x4', kind: 'erasetext', box },
      ],
    });
    expect(parseDoc(broken, 100, 50).shapes).toEqual([
      { id: 'x1', kind: 'erase', box, color: null },
      { id: 'x2', kind: 'erase', box, color: null },
      { id: 'x3', kind: 'erasetext', box, spots },
    ]);
  });

  it('changes effect strength, mode and erase fill', () => {
    const blur: Shape = { id: 'b', kind: 'blur', box: { x: 0, y: 0, width: 5, height: 5 }, mode: 'pixelate', block: 12 };
    expect(applyStyle(blur, { pixelSize: 20 })).toEqual({ ...blur, block: 20 });
    // The other mode's strength does not apply.
    expect(applyStyle(blur, { blurRadius: 30 })).toEqual(blur);
    expect(applyStyle(blur, { effect: 'blur', blurRadius: 30 })).toEqual({ ...blur, mode: 'blur', block: 30 });
    expect(applyStyle(blur, { pixelSize: 500 })).toEqual({ ...blur, block: 64 });
    // A blur area cannot become an erase.
    expect(applyStyle(blur, { effect: 'erase' })).toEqual(blur);
    const erase: Shape = { id: 'e', kind: 'erase', box: { x: 0, y: 0, width: 5, height: 5 }, color: null };
    expect(applyStyle(erase, { eraseFill: '#00ff00', color: '#ff0000' })).toEqual({ ...erase, color: '#00ff00' });
    expect(applyStyle({ ...erase, color: '#00ff00' }, { eraseFill: null })).toEqual(erase);
    expect(applyStyle(erase, { color: '#ff0000' })).toEqual(erase);
    const text: Shape = { id: 't', kind: 'erasetext', box: { x: 0, y: 0, width: 5, height: 5 }, spots: [] };
    expect(applyStyle(text, { eraseFill: '#00ff00', effect: 'blur' })).toEqual(text);
  });

  it('erase areas resize; erased text stays where its text was', () => {
    const box = { x: 10, y: 10, width: 20, height: 10 };
    const erase: Shape = { id: 'e', kind: 'erase', box, color: null };
    expect(handlePoints(erase)).toHaveLength(8);
    expect(resize(erase, 'se', { x: 40, y: 30 })).toMatchObject({ box: { x: 10, y: 10, width: 30, height: 20 } });
    expect(translate(erase, 5, 5)).toMatchObject({ box: { x: 15, y: 15 } });
    const text: Shape = { id: 't', kind: 'erasetext', box, spots: [{ ...box, color: '#ffffff' }] };
    expect(handlePoints(text)).toEqual([]);
    expect(translate(text, 5, 5)).toBe(text);
    expect(resize(text, 'se', { x: 40, y: 30 })).toBe(text);
  });

  it('loads arrows saved before head styles as plain arrows', () => {
    const old = JSON.stringify({ ...emptyDoc(100, 50), shapes: [arrow, { ...arrow, id: 's9', head: 'spiral' }, { ...arrow, id: 's8', head: 'fat' }] });
    const shapes = parseDoc(old, 100, 50).shapes;
    expect(shapes).toHaveLength(3);
    expect(shapes.map((s) => (s.kind === 'arrow' ? (s.head ?? 'plain') : null))).toEqual(['plain', 'plain', 'fat']);
    expect(applyStyle(arrow, { arrow: 'double' })).toMatchObject({ head: 'double' });
    expect(applyStyle(rect, { arrow: 'double' })).not.toHaveProperty('head');
  });

  it('reads a selected shape back into the style controls', () => {
    const base = { color: '#000000', width: 3, fontSize: 20, fill: false, effect: 'pixelate' as const, blurRadius: 8, pixelSize: 8, eraseFill: null, arrow: 'plain' as const };
    expect(styleFrom({ ...arrow, head: 'fat' } as Shape, base)).toMatchObject({ arrow: 'fat', width: 2 });
    expect(styleFrom(rect, base)).toEqual({ ...base, color: '#f00', width: 4 });
    const hl: Shape = { id: 'h', kind: 'highlighter', points: [{ x: 0, y: 0 }], color: '#ff0', width: 25 };
    expect(styleFrom(hl, base)).toMatchObject({ color: '#ff0', width: 5 });
    const text: Shape = { id: 't', kind: 'text', box: { x: 0, y: 0, width: 1, height: 1 }, text: 'a', color: '#0f0', fontSize: 33 };
    expect(styleFrom(text, base)).toMatchObject({ color: '#0f0', fontSize: 33, width: 3 });
    expect(styleFrom(step('s1'), base)).toMatchObject({ fontSize: 16 });
    const blur: Shape = { id: 'b', kind: 'blur', box: { x: 0, y: 0, width: 5, height: 5 }, mode: 'blur', block: 12 };
    expect(styleFrom(blur, base)).toMatchObject({ effect: 'blur', blurRadius: 12, pixelSize: 8, color: '#000000' });
    expect(styleFrom({ ...blur, mode: 'pixelate', block: 20 }, base)).toMatchObject({ effect: 'pixelate', pixelSize: 20, blurRadius: 8 });
    const erase: Shape = { id: 'e', kind: 'erase', box: { x: 0, y: 0, width: 5, height: 5 }, color: '#abcdef' };
    expect(styleFrom(erase, base)).toEqual({ ...base, effect: 'erase', eraseFill: '#abcdef' });
    expect(styleFrom({ id: 't', kind: 'erasetext', box: erase.box, spots: [] }, base)).toEqual({ ...base, effect: 'eraseText' });
  });
});
