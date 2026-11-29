import { describe, expect, it } from 'vitest';
import type { Doc, Shape } from './types';
import { CANVAS_LIMIT, canvasBox, flattenPlan } from './canvas';
import { hitTest } from './hittest';
import { IMAGE_GAP, addImage, blits, contentBox, keepParts, outputScale, partsInUse, pixelsBox, resizeImage, type ImageShape } from './images';
import { addShape, emptyDoc, handlePoints, isEmpty, parseDoc, serialize, translate } from './shapes';
import { drag, type Gesture } from './tools';

const base = (scale: number | null = null): Doc => ({ ...emptyDoc(100, 50), scale });
const line = (ax: number, ay: number, bx: number, by: number, width = 2): Shape => ({
  id: 'l1',
  kind: 'line',
  a: { x: ax, y: ay },
  b: { x: bx, y: by },
  color: '#000',
  width,
});
const imageOf = (doc: Doc, id: string): ImageShape => doc.shapes.find((s) => s.id === id) as ImageShape;

describe('placing an added capture', () => {
  it('goes right of the capture with a gap, top-aligned, at its natural size', () => {
    const { doc, id } = addImage(base(), 1, 40, 30, null);
    expect(imageOf(doc, id)).toMatchObject({ kind: 'image', part: 1, pw: 40, ph: 30, scale: 1, box: { x: 100 + IMAGE_GAP, y: 0, width: 40, height: 30 } });
  });

  it('goes right of annotations that stick out, and of earlier images', () => {
    const withLine = addShape(base(), line(10, -10, 180.4, 20, 2));
    const first = addImage(withLine, 1, 40, 30, null);
    expect(imageOf(first.doc, first.id).box).toEqual({ x: Math.ceil(181.4) + IMAGE_GAP, y: -11, width: 40, height: 30 });
    const second = addImage(first.doc, 2, 10, 10, null);
    const firstBox = imageOf(first.doc, first.id).box;
    expect(imageOf(second.doc, second.id).box.x).toBe(firstBox.x + firstBox.width + IMAGE_GAP);
  });

  it('sizes captures of another pixel density to match the capture', () => {
    // A 1x capture added to a 2x one is shown twice as large in image pixels.
    const low = addImage(base(2), 1, 40, 30, 1);
    expect(imageOf(low.doc, low.id)).toMatchObject({ scale: 0.5, box: { width: 80, height: 60 } });
    expect(outputScale(low.doc)).toBe(1);
    // A 2x capture added to a 1x one is half as large, and the output goes 2x.
    const high = addImage(base(1), 1, 40, 30, 2);
    expect(imageOf(high.doc, high.id)).toMatchObject({ scale: 2, box: { width: 20, height: 15 } });
    expect(outputScale(high.doc)).toBe(2);
    // Unknown density on either side: pixel for pixel.
    expect(imageOf(addImage(base(null), 1, 40, 30, 2).doc, 's1').scale).toBe(1);
    expect(outputScale(base())).toBe(1);
  });

  it('stays below every annotation, above earlier images', () => {
    const withLine = addShape(base(), line(0, 0, 10, 10));
    const a = addImage(withLine, 1, 10, 10, null);
    const b = addImage(a.doc, 2, 10, 10, null);
    expect(b.doc.shapes.map((s) => s.kind)).toEqual(['image', 'image', 'line']);
    expect(b.doc.shapes.map((s) => s.id)).toEqual([a.id, b.id, 'l1']);
    expect(new Set(b.doc.shapes.map((s) => s.id)).size).toBe(3);
  });
});

describe('bounds with images', () => {
  it('unions the capture with every image', () => {
    const { doc } = addImage(base(), 1, 40, 80, null);
    expect(pixelsBox(doc)).toEqual({ x: 0, y: 0, width: 100 + IMAGE_GAP + 40, height: 80 });
    expect(canvasBox(doc)).toEqual(pixelsBox(doc));
    expect(contentBox(doc)).toEqual(pixelsBox(doc));
  });

  it('pads around the union and is not cut by the growth limit', () => {
    const { doc } = addImage(base(), 1, CANVAS_LIMIT + 500, 20, null);
    const padded = { ...doc, padding: 10 };
    const box = canvasBox(padded);
    expect(box).toEqual({ x: -10, y: -10, width: 100 + IMAGE_GAP + CANVAS_LIMIT + 500 + 20, height: 70 });
  });

  it('grows past an image moved left of the capture', () => {
    const { doc, id } = addImage(base(), 1, 40, 30, null);
    const moved = { ...doc, shapes: doc.shapes.map((s) => (s.id === id ? translate(s, -300, 0) : s)) };
    expect(canvasBox(moved).x).toBe(100 + IMAGE_GAP - 300);
  });
});

describe('image elements', () => {
  it('are hit only where no annotation is', () => {
    const { doc, id } = addImage(base(), 1, 40, 30, null);
    const x = 100 + IMAGE_GAP;
    const withLine = addShape(doc, line(x, 10, x + 40, 10, 4));
    expect(hitTest(withLine, { x: x + 20, y: 10 }, 1)).toBe('l1');
    expect(hitTest(withLine, { x: x + 20, y: 25 }, 1)).toBe(id);
    // Even when an image ends up last in the list, annotations win.
    const reordered = { ...withLine, shapes: [...withLine.shapes].reverse() };
    expect(hitTest(reordered, { x: x + 20, y: 10 }, 1)).toBe('l1');
  });

  it('resize from a corner keeping the aspect; Shift frees it', () => {
    const { doc, id } = addImage(base(), 1, 40, 20, null);
    const img = imageOf(doc, id);
    const { x, y } = img.box;
    expect(handlePoints(img)).toHaveLength(8);
    expect(resizeImage(img, 'se', { x: x + 80, y: y + 10 }, false).box).toEqual({ x, y, width: 80, height: 40 });
    expect(resizeImage(img, 'se', { x: x + 80, y: y + 10 }, true).box).toEqual({ x, y, width: 80, height: 10 });
    // The opposite corner stays put.
    expect(resizeImage(img, 'nw', { x: x - 40, y: y + 5 }, false).box).toEqual({ x: x - 40, y: y - 20, width: 80, height: 40 });
    // An edge handle keeps the aspect too.
    expect(resizeImage(img, 'e', { x: x + 20, y: 0 }, false).box).toEqual({ x, y, width: 20, height: 10 });
    expect(resizeImage(img, 's', { x: 0, y: y + 40 }, false).box).toEqual({ x, y, width: 80, height: 40 });
    // Never smaller than a few pixels, never flipped.
    const tiny = resizeImage(img, 'se', { x: x - 100, y: y - 100 }, false).box;
    expect(tiny.width).toBeGreaterThan(0);
    expect(tiny.height).toBeGreaterThan(0);
  });

  it('resizes through the drag gesture with Shift as the free modifier', () => {
    const { doc, id } = addImage(base(), 1, 40, 20, null);
    const img = imageOf(doc, id);
    const g: Gesture = { kind: 'resize', handle: 'se', base: img, shape: img };
    const at = { x: img.box.x + 80, y: img.box.y + 10 };
    expect((drag(g, at, false) as { shape: ImageShape }).shape.box.height).toBe(40);
    expect((drag(g, at, true) as { shape: ImageShape }).shape.box.height).toBe(10);
  });

  it('make a document non-empty and list the parts in use', () => {
    const { doc } = addImage(base(), 3, 4, 4, null);
    expect(isEmpty(doc)).toBe(false);
    expect(partsInUse(addImage(doc, 5, 4, 4, null).doc)).toEqual([3, 5]);
  });
});

describe('stored documents', () => {
  it('load from before images and density', () => {
    const old = JSON.stringify({ version: 1, width: 100, height: 50, shapes: [line(0, 0, 5, 5)], crop: null, background: null, padding: 0 });
    const doc = parseDoc(old, 100, 50);
    expect(doc.scale).toBeNull();
    expect(doc.shapes).toHaveLength(1);
  });

  it('round-trip images and density, dropping broken image entries', () => {
    const { doc } = addImage(base(2), 1, 40, 30, 2);
    const parsed = parseDoc(serialize(doc), 100, 50);
    expect(parsed).toEqual(doc);
    const broken = JSON.parse(serialize(doc));
    broken.shapes.push({ ...broken.shapes[0], id: 's9', part: 'x' });
    broken.shapes.push({ ...broken.shapes[0], id: 's10', part: 0 });
    broken.shapes.push({ ...broken.shapes[0], id: 's11', pw: -1 });
    broken.scale = -2;
    const again = parseDoc(JSON.stringify(broken), 100, 50);
    expect(again.shapes.map((s) => s.id)).toEqual(['s1']);
    expect(again.scale).toBeNull();
  });

  it('drop images whose pixels are not available', () => {
    const a = addImage(base(), 1, 4, 4, null);
    const b = addImage(a.doc, 2, 4, 4, null);
    expect(partsInUse(keepParts(b.doc, new Set([2])))).toEqual([2]);
    expect(keepParts(b.doc, new Set([1, 2]))).toBe(b.doc);
  });
});

describe('flattening with images', () => {
  it('draws every image at its offset in output pixels', () => {
    const withLine = addShape(base(), line(-20, 0, 0, 0, 2));
    const { doc, id } = addImage(withLine, 1, 40, 30, null);
    const plan = flattenPlan(doc);
    const img = imageOf(doc, id);
    expect(plan.scale).toBe(1);
    const out = blits(doc, plan);
    expect(out[0]).toEqual({ source: 'base', x: plan.offsetX, y: plan.offsetY, width: 100, height: 50, smooth: false });
    expect(out[1]).toEqual({ source: 1, x: img.box.x + plan.offsetX, y: img.box.y + plan.offsetY, width: 40, height: 30, smooth: false });
  });

  it('goes to the highest density, repeating pixels for whole ratios', () => {
    // 1x capture + 2x capture: output at 2x, the 1x capture doubled pixel for pixel.
    const { doc } = addImage(base(1), 1, 40, 30, 2);
    const plan = flattenPlan(doc);
    expect(plan.scale).toBe(2);
    expect(plan.width).toBe(2 * (100 + IMAGE_GAP + 20));
    expect(plan.height).toBe(2 * 50);
    const [b, i] = blits(doc, plan);
    expect(b).toMatchObject({ width: 200, height: 100, smooth: false });
    expect(i).toMatchObject({ x: 2 * (100 + IMAGE_GAP), width: 40, height: 30, smooth: false });
  });

  it('smooths ratios that are not whole', () => {
    const { doc, id } = addImage(base(), 1, 40, 30, null);
    const img = imageOf(doc, id);
    const resized = { ...doc, shapes: doc.shapes.map((s) => (s.id === id ? resizeImage(img, 'se', { x: img.box.x + 60, y: 0 }, false) : s)) };
    expect(blits(resized, flattenPlan(resized))[1].smooth).toBe(true);
    const mixed = addImage(base(2), 1, 30, 30, 3);
    const plan = flattenPlan(mixed.doc);
    expect(plan.scale).toBe(1.5);
    expect(blits(mixed.doc, plan)[0].smooth).toBe(true);
  });
});
