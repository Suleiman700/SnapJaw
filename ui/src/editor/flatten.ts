// Flatten at the capture's native resolution (spec §3): draw everything on an
// offscreen canvas of the image's size, crop, and hand PNG bytes to Rust, which
// encodes them with the user's output settings.

import type { Doc } from './model/types';
import { drawAnnotations, outputBox } from './render';

export async function flattenPng(doc: Doc, base: HTMLCanvasElement): Promise<Uint8Array> {
  const full = document.createElement('canvas');
  full.width = doc.width;
  full.height = doc.height;
  const ctx = full.getContext('2d')!;
  ctx.drawImage(base, 0, 0);
  drawAnnotations(ctx, base, doc, document.createElement('canvas'));

  let target = full;
  if (doc.crop) {
    const out = outputBox(doc);
    target = document.createElement('canvas');
    target.width = out.width;
    target.height = out.height;
    target.getContext('2d')!.drawImage(full, out.x, out.y, out.width, out.height, 0, 0, out.width, out.height);
  }
  const blob = await new Promise<Blob>((resolve, reject) => {
    target.toBlob((b) => (b ? resolve(b) : reject(new Error('the image could not be encoded'))), 'image/png');
  });
  return new Uint8Array(await blob.arrayBuffer());
}
