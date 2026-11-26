<script lang="ts">
  import { onMount } from 'svelte';
  import { cssToDesktop, desktopRectToCss, hit, unitsPerCss, type Frame, type Point } from './coords';
  import { confirm, initial, move, press, release, visible, type RegionState } from './selection';
  import { loupeSource, sizeLabel } from './loupe';
  import {
    focusSelf,
    onAreas,
    onStart,
    overlayCancel,
    overlayFinish,
    overlayInit,
    overlayReady,
    shareAreas,
    type SharedAreas,
  } from './api';
  import { t } from '../lib/i18n';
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

  async function start() {
    const next = await overlayInit();
    if (!next) return;
    init = next;
    finishing = false;
    region = initial(next.multi);
    others = new Map();
    cursor = null;
    cursorCss = null;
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
    const ctx = canvas.getContext('2d')!;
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
      case 'region': {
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
    }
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

    ctx.fillStyle = 'rgba(0, 0, 0, 0.35)';
    ctx.fillRect(0, 0, w, h);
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
    if (init.mode === 'region' && last) {
      const c = desktopRectToCss(frame, last);
      const scale = init.imageWidth / init.bounds.width;
      drawLabel(ctx, sizeLabel(last.width, last.height, scale), c.x, Math.max(0, c.y - 26));
    }
    if (init.mode === 'region' && cursorCss && cursor && init.frameUrl) {
      drawLoupe(ctx, init, cursorCss.x, cursorCss.y, `${cursor.x}, ${cursor.y}`);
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

  function drawLoupe(ctx: CanvasRenderingContext2D, i: OverlayInit, x: number, y: number, coords: string) {
    const imagePerCss = i.imageWidth / window.innerWidth;
    const src = loupeSource(x, y, imagePerCss, i.magnifierZoom, LOUPE_CSS, window.devicePixelRatio);
    // Keep the loupe on screen: flip to the other side near the right/bottom edges.
    const lx = x + 20 + LOUPE_CSS > window.innerWidth ? x - 20 - LOUPE_CSS : x + 20;
    const ly = y + 20 + LOUPE_CSS + 26 > window.innerHeight ? y - 20 - LOUPE_CSS - 26 : y + 20;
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
    drawLabel(ctx, coords, lx, ly + LOUPE_CSS + 4);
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
    if (init.mode === 'region') region = press(region, at(e), e.shiftKey);
    draw();
  }

  function onMove(e: PointerEvent) {
    if (!init) return;
    cursor = at(e);
    cursorCss = { x: e.clientX, y: e.clientY };
    if (init.mode === 'region' && region.drag) {
      region = move(region, cursor);
      share();
    }
    draw();
  }

  function onUp(e: PointerEvent) {
    if (!init || e.button !== 0) return;
    const p = at(e);
    if (init.mode === 'region') {
      const step = release(move(region, p));
      region = step.state;
      share();
      if (step.done) finish({ kind: 'areas', rects: [...othersAreas(), ...step.done] });
    } else if (init.mode === 'window') {
      const w = hit(init.windows, p);
      if (w) finish({ kind: 'window', id: w.id });
    } else {
      const m = hit(init.monitors, p);
      if (m) finish({ kind: 'screen', monitor_id: m.id });
    }
    draw();
  }

  function onKey(e: KeyboardEvent) {
    if (!init) return;
    if (e.key === 'Escape') {
      cancel();
    } else if (e.key === 'Enter') {
      if (init.mode === 'region') {
        const own = confirm(region) ?? [];
        const all = [...othersAreas(), ...own];
        if (all.length > 0) finish({ kind: 'areas', rects: all });
      } else if (init.mode === 'window') {
        const w = cursor ? hit(init.windows, cursor) : undefined;
        if (w) finish({ kind: 'window', id: w.id });
      } else {
        const m = cursor ? hit(init.monitors, cursor) : undefined;
        if (m) finish({ kind: 'screen', monitor_id: m.id });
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

<svelte:window onkeydown={onKey} />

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
