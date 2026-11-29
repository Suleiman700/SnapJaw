// Flatten at the capture's native resolution (spec §3): draw the output area —
// the crop, or the whole canvas including annotations outside the image — on an
// offscreen canvas at image scale, and hand PNG bytes to Rust, which encodes
// them with the user's output settings.

import type { Doc } from './model/types';
import { flattenPlan } from './model/canvas';
import { drawAnnotations } from './render';

export async function flattenPng(doc: Doc, base: HTMLCanvasElement): Promise<Uint8Array> {
  const plan = flattenPlan(doc);
  const target = document.createElement('canvas');
  target.width = plan.width;
  target.height = plan.height;
  const ctx = target.getContext('2d')!;
  if (plan.background) {
    ctx.fillStyle = plan.background;
    ctx.fillRect(0, 0, plan.width, plan.height);
  }
  // Whole-pixel offset: the image lands on output pixels 1:1.
  ctx.translate(plan.offsetX, plan.offsetY);
  ctx.drawImage(base, 0, 0);
  drawAnnotations(ctx, base, doc, document.createElement('canvas'));
  const blob = await new Promise<Blob>((resolve, reject) => {
    target.toBlob((b) => (b ? resolve(b) : reject(new Error('the image could not be encoded'))), 'image/png');
  });
  return new Uint8Array(await blob.arrayBuffer());
}
