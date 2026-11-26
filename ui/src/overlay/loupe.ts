// Magnifier loupe: which frame pixels to enlarge around the cursor.

export interface SourceRect {
  sx: number;
  sy: number;
  sw: number;
  sh: number;
}

/**
 * Frame-image rectangle shown in a square loupe of `loupeCss` CSS pixels at
 * `zoom` screen pixels per frame pixel, centred on the cursor. `imagePerCss` is
 * frame pixels per CSS pixel (imageWidth / window.innerWidth).
 */
export function loupeSource(
  cursorCssX: number,
  cursorCssY: number,
  imagePerCss: number,
  zoom: number,
  loupeCss: number,
  devicePixelRatio: number,
): SourceRect {
  const size = Math.max(1, Math.round((loupeCss * devicePixelRatio) / zoom));
  const cx = Math.floor(cursorCssX * imagePerCss);
  const cy = Math.floor(cursorCssY * imagePerCss);
  const half = Math.floor(size / 2);
  return { sx: cx - half, sy: cy - half, sw: size, sh: size };
}

/** "1280 × 720" label for a selection, in output pixels at Native resolution. */
export function sizeLabel(widthUnits: number, heightUnits: number, outputScale: number): string {
  return `${Math.round(widthUnits * outputScale)} × ${Math.round(heightUnits * outputScale)}`;
}
