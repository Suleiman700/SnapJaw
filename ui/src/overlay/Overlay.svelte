<script lang="ts">
  import { onMount } from 'svelte';
  import { t, type StringKey } from '../lib/i18n';
  import { cssToDesktop, desktopRectToCss, hit, unitsPerCss, type Frame, type Point } from './coords';
  import { confirm, initial, move, press, release, visible, type RegionState } from './selection';
  import { loupeSource, sizeLabel } from './loupe';
  import { constrain, formatColor, imagePixel, otherFormat, rulerLabels, type CssPoint, type Rgb } from './tools';
  import {
    focusSelf,
    onAreas,
    onStart,
    overlayCancel,
    overlayFinish,
    overlayInit,
    overlayPickColor,
    overlayReady,
    shareAreas,
    type SharedAreas,
  } from './api';
  import type { OverlayInit, Rect, Selection } from './types';

  const LOUPE_CSS = 120;
  const ACCENT = '#1f6feb';

  let frameCanvas = $state<HTMLCanvasElement>();
  let uiCanvas = $state<HTMLCanvasElement>();

  // Imperative drawing state (not rendered by Svelte).
  let init: OverlayInit | null = null;
  let frame: Frame = { originX: 0, originY: 0, unitsPerCss: 1 };
  let region: RegionState = initial(false);
  let others = new Map<number, SharedAreas>();
  let cursor: Point | null = null;
  let cursorCss: { x: number; y: number } | null = null;
  let finishing = false;
  // Ruler: the measured line in CSS pixels of this overlay.
  let ruler: { from: CssPoint; to: CssPoint; dragging: boolean } | null = null;

  /** Region-like modes select areas with the region state machine. */
  const selectsAreas = (i: OverlayInit) => i.mode === 'region' || i.mode === 'ocr';

  async function start() {
    const next = await overlayInit();
    if (!next) return;
    init = next;
    finishing = false;
    region = initial(next.multi);
    others = new Map();
    cursor = null;
    cursorCss = null;
    ruler = null;
    frame = {
      originX: next.bounds.x,
      originY: next.bounds.y,
      unitsPerCss: unitsPerCss(next.units, window.devicePixelRatio),
    };
    if (!(await drawFrame(next))) {
      await overlayCancel();
      return;
    }
    draw();
    await overlayReady(next.sessionId);
  }

  async function drawFrame(i: OverlayInit): Promise<boolean> {
    const canvas = frameCanvas!;
    const ctx = canvas.getContext('2d', { willReadFrequently: i.mode === 'color_picker' })!;
    canvas.width = i.imageWidth;
    canvas.height = i.imageHeight;
    if (!i.frameUrl) {
      ctx.clearRect(0, 0, canvas.width, canvas.height);
      return true; // freeze off: the live desktop shows through
    }
    try {
      const response = await fetch(i.frameUrl);
      const bytes = await response.arrayBuffer();
      ctx.putImageData(new ImageData(new Uint8ClampedArray(bytes), i.imageWidth, i.imageHeight), 0, 0);
      return true;
    } catch {
      return false;
    }
  }

  function othersAreas(): Rect[] {
    return [...others.values()].flatMap((o) => o.areas);
  }

  function highlights(i: OverlayInit): Rect[] {
    switch (i.mode) {
      case 'region':
      case 'ocr': {
        const mirrored = [...others.values()].flatMap((o) => (o.drag ? [...o.areas, o.drag] : o.areas));
        return [...mirrored, ...visible(region)];
      }
      case 'window': {
        const w = cursor ? hit(i.windows, cursor) : undefined;
        return w ? [w] : [];
      }
      case 'screen': {
        const m = cursor ? hit(i.monitors, cursor) : undefined;
        return m ? [m] : [];
      }
      case 'color_picker':
      case 'ruler':
        return [];
    }
  }

  function pixelAt(i: OverlayInit, x: number, y: number): Rgb {
    const p = imagePixel({ x, y }, i.imageWidth / window.innerWidth, i.imageWidth, i.imageHeight);
    const d = frameCanvas!.getContext('2d', { willReadFrequently: true })!.getImageData(p.x, p.y, 1, 1).data;
    return { r: d[0], g: d[1], b: d[2] };
  }

  function draw() {
    const canvas = uiCanvas;
    if (!canvas) return;
    const dpr = window.devicePixelRatio;
    const w = window.innerWidth;
    const h = window.innerHeight;
    canvas.width = Math.round(w * dpr);
    canvas.height = Math.round(h * dpr);
    const ctx = canvas.getContext('2d')!;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, w, h);
    if (!init) return;

    // The colour picker and ruler look at the screen as it is: no dimming.
    if (init.mode !== 'color_picker' && init.mode !== 'ruler') {
      ctx.fillStyle = 'rgba(0, 0, 0, 0.35)';
      ctx.fillRect(0, 0, w, h);
    }
    const rects = highlights(init);
    for (const r of rects) {
      const c = desktopRectToCss(frame, r);
      ctx.clearRect(c.x, c.y, c.width, c.height);
      ctx.strokeStyle = ACCENT;
      ctx.lineWidth = 2;
      ctx.strokeRect(c.x + 1, c.y + 1, Math.max(0, c.width - 2), Math.max(0, c.height - 2));
    }
    const last = rects.at(-1);
    if (init.scrolling && !last) {
      ctx.font = '12px system-ui, sans-serif';
      const hint = t('scroll.overlayHint');
      drawLabel(ctx, hint, Math.max(0, (w - ctx.measureText(hint).width - 12) / 2), 24);
    }
    if (selectsAreas(init) && last) {
      const c = desktopRectToCss(frame, last);
      const scale = init.imageWidth / init.bounds.width;
      drawLabel(ctx, sizeLabel(last.width, last.height, scale), c.x, Math.max(0, c.y - 26));
    }
    if (init.mode === 'ruler' && ruler) drawRuler(ctx, init, ruler.from, ruler.to);
    if (cursorCss && cursor && init.frameUrl) {
      if (selectsAreas(init)) {
        drawLoupe(ctx, init, cursorCss.x, cursorCss.y, [`${cursor.x}, ${cursor.y}`]);
      } else if (init.mode === 'color_picker') {
        const c = pixelAt(init, cursorCss.x, cursorCss.y);
        drawLoupe(ctx, init, cursorCss.x, cursorCss.y, [formatColor(c, 'hex'), formatColor(c, 'rgb')], c);
      }
    }
    if (init.mode === 'ocr' || init.mode === 'color_picker' || init.mode === 'ruler') {
      const other = t(`overlay.format.${otherFormat(init.colorFormat)}` as StringKey);
      const hint = t(`overlay.hint.${init.mode}` as StringKey, { other });
      ctx.font = '13px system-ui, sans-serif';
      const width = ctx.measureText(hint).width + 12;
      drawLabel(ctx, hint, (w - width) / 2, 12);
    }
  }

  function drawLabel(ctx: CanvasRenderingContext2D, text: string, x: number, y: number) {
    ctx.font = '12px system-ui, sans-serif';
    const width = ctx.measureText(text).width + 12;
    ctx.fillStyle = 'rgba(0, 0, 0, 0.75)';
    ctx.fillRect(x, y, width, 22);
    ctx.fillStyle = '#ffffff';
    ctx.fillText(text, x + 6, y + 15);
  }

  function drawLoupe(
    ctx: CanvasRenderingContext2D,
    i: OverlayInit,
    x: number,
    y: number,
    labels: string[],
    swatch?: Rgb,
  ) {
    const imagePerCss = i.imageWidth / window.innerWidth;
    const src = loupeSource(x, y, imagePerCss, i.magnifierZoom, LOUPE_CSS, window.devicePixelRatio);
    const below = labels.length * 26;
    // Keep the loupe on screen: flip to the other side near the right/bottom edges.
    const lx = x + 20 + LOUPE_CSS > window.innerWidth ? x - 20 - LOUPE_CSS : x + 20;
    const ly = y + 20 + LOUPE_CSS + below > window.innerHeight ? y - 20 - LOUPE_CSS - below : y + 20;
    ctx.imageSmoothingEnabled = false;
    ctx.drawImage(frameCanvas!, src.sx, src.sy, src.sw, src.sh, lx, ly, LOUPE_CSS, LOUPE_CSS);
    ctx.strokeStyle = '#ffffff';
    ctx.lineWidth = 2;
    ctx.strokeRect(lx, ly, LOUPE_CSS, LOUPE_CSS);
    ctx.strokeStyle = ACCENT;
    ctx.lineWidth = 1;
    ctx.beginPath();
    ctx.moveTo(lx + LOUPE_CSS / 2, ly);
    ctx.lineTo(lx + LOUPE_CSS / 2, ly + LOUPE_CSS);
    ctx.moveTo(lx, ly + LOUPE_CSS / 2);
    ctx.lineTo(lx + LOUPE_CSS, ly + LOUPE_CSS / 2);
    ctx.stroke();
    labels.forEach((text, n) => drawLabel(ctx, text, lx, ly + LOUPE_CSS + 4 + n * 26));
    if (swatch) {
      ctx.fillStyle = `rgb(${swatch.r}, ${swatch.g}, ${swatch.b})`;
      ctx.fillRect(lx + LOUPE_CSS - 22, ly + LOUPE_CSS + 4, 22, 22);
      ctx.strokeStyle = '#ffffff';
      ctx.strokeRect(lx + LOUPE_CSS - 22, ly + LOUPE_CSS + 4, 22, 22);
    }
  }

  function drawRuler(ctx: CanvasRenderingContext2D, i: OverlayInit, a: CssPoint, b: CssPoint) {
    ctx.strokeStyle = 'rgba(31, 111, 235, 0.6)';
    ctx.setLineDash([4, 4]);
    ctx.lineWidth = 1;
    ctx.strokeRect(Math.min(a.x, b.x) + 0.5, Math.min(a.y, b.y) + 0.5, Math.abs(b.x - a.x), Math.abs(b.y - a.y));
    ctx.setLineDash([]);
    ctx.strokeStyle = ACCENT;
    ctx.lineWidth = 2;
    ctx.beginPath();
    ctx.moveTo(a.x, a.y);
    ctx.lineTo(b.x, b.y);
    ctx.stroke();
    for (const p of [a, b]) {
      ctx.fillStyle = ACCENT;
      ctx.fillRect(p.x - 3, p.y - 3, 6, 6);
    }
    const lines = rulerLabels(a, b, i.imageWidth / window.innerWidth, i.units);
    const lx = Math.min(Math.max(b.x + 12, 0), window.innerWidth - 220);
    const ly = Math.min(Math.max(b.y + 12, 0), window.innerHeight - lines.length * 26);
    lines.forEach((text, n) => drawLabel(ctx, text, lx, ly + n * 26));
  }

  function share() {
    if (!init) return;
    const drag = region.drag;
    void shareAreas({
      sessionId: init.sessionId,
      monitorId: init.monitorId,
      areas: region.areas,
      drag: drag ? visible(region).at(-1)! : null,
    });
  }

  function finish(selection: Selection) {
    if (!init || finishing) return;
    finishing = true;
    const sessionId = init.sessionId;
    init = null;
    draw();
    void overlayFinish(sessionId, selection);
  }

  function pickColor(i: OverlayInit, x: number, y: number, alternate: boolean) {
    if (finishing) return;
    finishing = true;
    const color = pixelAt(i, x, y);
    init = null;
    draw();
    void overlayPickColor(i.sessionId, color, alternate);
  }

  function cancel() {
    init = null;
    draw();
    void overlayCancel();
  }

  function at(e: PointerEvent): Point {
    return cssToDesktop(frame, e.clientX, e.clientY);
  }

  function onDown(e: PointerEvent) {
    if (!init || e.button !== 0) return;
    uiCanvas!.setPointerCapture(e.pointerId);
    if (selectsAreas(init)) region = press(region, at(e), e.shiftKey);
    if (init.mode === 'ruler') {
      const p = { x: e.clientX, y: e.clientY };
      ruler = { from: p, to: p, dragging: true };
    }
    draw();
  }

  function onMove(e: PointerEvent) {
    if (!init) return;
    cursor = at(e);
    cursorCss = { x: e.clientX, y: e.clientY };
    if (selectsAreas(init) && region.drag) {
      region = move(region, cursor);
      share();
    }
    if (init.mode === 'ruler' && ruler?.dragging) {
      ruler = { ...ruler, to: constrain(ruler.from, cursorCss, e.shiftKey) };
    }
    draw();
  }

  function onUp(e: PointerEvent) {
    if (!init || e.button !== 0) return;
    const p = at(e);
    if (selectsAreas(init)) {
      const step = release(move(region, p));
      region = step.state;
      share();
      if (step.done) finish({ kind: 'areas', rects: [...othersAreas(), ...step.done] });
    } else if (init.mode === 'window') {
      const w = hit(init.windows, p);
      if (w) finish({ kind: 'window', id: w.id });
    } else if (init.mode === 'screen') {
      const m = hit(init.monitors, p);
      if (m) finish({ kind: 'screen', monitor_id: m.id });
    } else if (init.mode === 'color_picker') {
      pickColor(init, e.clientX, e.clientY, e.shiftKey);
    } else if (init.mode === 'ruler' && ruler) {
      ruler = { ...ruler, to: constrain(ruler.from, { x: e.clientX, y: e.clientY }, e.shiftKey), dragging: false };
    }
    draw();
  }

  function onKey(e: KeyboardEvent) {
    if (!init) return;
    if (e.key === 'Escape') {
      cancel();
    } else if (e.key === 'Enter') {
      if (selectsAreas(init)) {
        const own = confirm(region) ?? [];
        const all = [...othersAreas(), ...own];
        if (all.length > 0) finish({ kind: 'areas', rects: all });
      } else if (init.mode === 'window') {
        const w = cursor ? hit(init.windows, cursor) : undefined;
        if (w) finish({ kind: 'window', id: w.id });
      } else if (init.mode === 'screen') {
        const m = cursor ? hit(init.monitors, cursor) : undefined;
        if (m) finish({ kind: 'screen', monitor_id: m.id });
      } else if (init.mode === 'color_picker' && cursorCss) {
        pickColor(init, cursorCss.x, cursorCss.y, e.shiftKey);
      }
    }
  }

  onMount(() => {
    const unlisten = [
      onStart(() => void start()),
      onAreas((p) => {
        if (init && p.sessionId === init.sessionId && p.monitorId !== init.monitorId) {
          others.set(p.monitorId, p);
          draw();
        }
      }),
    ];
    void start();
    return () => unlisten.forEach((u) => void u.then((f) => f()));
  });
</script>

<svelte:window onkeydown={onKey} onresize={() => draw()} />

<canvas bind:this={frameCanvas} class="frame"></canvas>
<canvas
  bind:this={uiCanvas}
  class="ui"
  onpointerdown={onDown}
  onpointermove={onMove}
  onpointerup={onUp}
  onpointerenter={() => void focusSelf()}
></canvas>

<style>
  canvas {
    position: fixed;
    inset: 0;
    width: 100vw;
    height: 100vh;
    display: block;
  }
</style>
