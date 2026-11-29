// Flatten at native resolution (spec §3): draw the output area — the crop, or
// the whole canvas including annotations and added captures outside the image —
// on an offscreen canvas at the highest pixel density among the captures, and
// hand PNG bytes to Rust, which encodes them with the user's output settings.

import type { Doc } from './model/types';
import { flattenPlan } from './model/canvas';
import { blits } from './model/images';
import { drawAnnotations, type Pixels } from './render';

/** `annotations: false` gives the pixels only (the captures on the canvas), for OCR. */
export async function flattenPng(doc: Doc, pixels: Pixels, { annotations = true } = {}): Promise<Uint8Array> {
  const plan = flattenPlan(doc);
  const target = document.createElement('canvas');
  target.width = plan.width;
  target.height = plan.height;
  const ctx = target.getContext('2d')!;
  if (plan.background) {
    ctx.fillStyle = plan.background;
    ctx.fillRect(0, 0, plan.width, plan.height);
  }
  // Whole output pixels: 1:1 and whole-number upscales repeat pixels exactly.
  ctx.imageSmoothingQuality = 'high';
  for (const b of blits(doc, plan)) {
    const source = b.source === 'base' ? pixels.base : pixels.parts.get(b.source);
    if (!source) continue;
    ctx.imageSmoothingEnabled = b.smooth;
    ctx.drawImage(source, b.x, b.y, b.width, b.height);
  }
  if (annotations) {
    ctx.imageSmoothingEnabled = true;
    ctx.setTransform(plan.scale, 0, 0, plan.scale, plan.offsetX * plan.scale, plan.offsetY * plan.scale);
    drawAnnotations(ctx, pixels, doc, document.createElement('canvas'));
  }
  const blob = await new Promise<Blob>((resolve, reject) => {
    target.toBlob((b) => (b ? resolve(b) : reject(new Error('the image could not be encoded'))), 'image/png');
  });
  return new Uint8Array(await blob.arrayBuffer());
}
