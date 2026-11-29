<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import ConfirmDialog from '../lib/ConfirmDialog.svelte';
  import { t } from '../lib/i18n';
  import { loadRgba } from '../lib/images';
  import { tooltip } from '../lib/tooltip';
  import * as api from './api';
  import { flattenPng } from './flatten';
  import { closePlan, escapeStep } from './model/close';
  import { handleHit, hitTest } from './model/hittest';
  import { commandFor, type Command } from './model/keymap';
  import {
    addShape,
    applyStyle,
    clampBox,
    emptyDoc,
    findShape,
    isEmpty,
    nextId,
    parseDoc,
    removeShape,
    replaceShape,
    serialize,
    styleFrom,
  } from './model/shapes';
  import { canvasBox, imageBox, outputScale, setBackground, setCrop, setPadding } from './model/canvas';
  import { addImage, isImage, keepParts, partsInUse } from './model/images';
  import { BLUR_RANGE, FONT_RANGE, PIXEL_RANGE, WIDTH_RANGE, stepValue } from './model/slider';
  import { recall, remember, toolFor, type ToolMemory } from './model/toolstyle';
  import { effectKey } from './model/effects';
  import { eraseSpots, ringMedian, type PixelSource } from './model/erase';
  import { FONT_FAMILY, HIGHLIGHTER_FACTOR, defaultStyle, fontFor, layoutText, toHex } from './model/style';
  import { LOUPE_CELLS, LOUPE_ZOOM, colorValue, loupeCells, loupePlacement } from './model/picker';
  import { IDLE, begin, draftOutline, drag, end, preview, textEraseArea, type Gesture } from './model/tools';
  import type { Box, Doc, EffectMode, Point, Shape, Style, Tool } from './model/types';
  import { canRedo, canUndo, commit, commitFrom, live, redo, start, undo, type History } from './model/undo';
  import { centerBox, fitBox, panBy, toImage, toScreen, zoomAt, type View } from './model/viewport';
  import { checkerPattern, drawAnnotations, drawCropShade, drawDraftOutline, drawPixels, drawSelection, drawSheet, intersect, type Pixels } from './render';
  import CanvasControl from './CanvasControl.svelte';
  import IconButton from './IconButton.svelte';
  import SidePanel from './SidePanel.svelte';
  import StyleBar from './StyleBar.svelte';
  import Toolbar from './Toolbar.svelte';

  type TextShape = Extract<Shape, { kind: 'text' }>;
  interface TextEdit {
    id: string | null;
    at: Point;
    value: string;
    color: string;
    fontSize: number;
  }

  const isMac = navigator.userAgent.includes('Mac');
  const density = window.devicePixelRatio || 1;

  let init = $state<api.EditorInit | null>(null);
  // `editor:history` can arrive while the image is still loading.
  let lateHistory: number | null | undefined = undefined;
  let failed = $state(false);
  let hist = $state.raw<History<Doc>>(start(emptyDoc(1, 1)));
  let tool = $state<Tool>('arrow');
  const defaults = defaultStyle(density);
  let style = $state<Style>(defaults);
  /** Each tool's last-used sizes this session. */
  let toolMemory: ToolMemory = {};
  /** The document before a slider drag began (`null`: not dragging). */
  let liveBase: Doc | null = null;
  let selected = $state<string | null>(null);
  let view = $state.raw<View>({ zoom: 1, panX: 0, panY: 0 });
  let viewW = $state(0);
  let viewH = $state(0);
  let notes = $state('');
  let message = $state('');
  let busy = $state(false);
  let panelOpen = $state(true);
  let confirmDelete = $state(false);
  let ocr = $state<api.OcrStatus>({ available: false, message: null });
  let text = $state<TextEdit | null>(null);
  let canvas = $state<HTMLCanvasElement>();
  let textArea = $state<HTMLTextAreaElement>();

  // Imperative drawing state (not rendered by Svelte).
  let base: HTMLCanvasElement | null = null;
  /** Pixels of the captures added to this one, by part number. */
  const parts = new Map<number, HTMLCanvasElement>();
  const scratch = document.createElement('canvas');
  const measureCtx = document.createElement('canvas').getContext('2d')!;
  let gesture: Gesture = IDLE;
  let panFrom: Point | null = null;
  let spaceDown = $state(false);
  let fitted = false;
  let closing = false;
  /** The document as last saved this session (`null`: not saved). */
  let savedDoc: Doc | null = null;
  let deleted = false;
  /** Pointer is over a shape another press would grab (idle, not panning). */
  let grabbable = $state(false);
  /** Colour-picker magnifier: where it is (stage CSS pixels) and the colour under the pointer. */
  let loupe = $state<{ x: number; y: number; hex: string } | null>(null);
  let loupeCanvas = $state<HTMLCanvasElement>();
  const loupeSource = document.createElement('canvas');
  let colorCopied = $state(false);
  let colorCopiedTimer = 0;
  let frame = 0;
  let notesTimer = 0;

  const doc = $derived(hist.present);
  const sheet = $derived(canvasBox(doc));
  let canvasOpen = $state(false);
  let addOpen = $state(false);
  let effectsOpen = $state(false);
  /** An "Erase text" area whose text is being found (outlined meanwhile). */
  let finding = $state<Box | null>(null);
  /** Automatic erase fills by area: sampling reads the capture's pixels. */
  const fillCache = new Map<string, string>();
  /** An "Add capture" is running (the window is hidden meanwhile). */
  let adding = false;
  let checker: { key: string; pattern: CanvasPattern | null } | null = null;
  const selectedShape = $derived(selected ? (findShape(doc, selected) ?? null) : null);

  function schedule() {
    if (frame) return;
    frame = requestAnimationFrame(() => {
      frame = 0;
      draw();
    });
  }

  $effect(() => {
    // Redraw whenever what is shown changes.
    void [doc, selected, view, viewW, viewH, tool, text, finding];
    schedule();
  });

  $effect(() => {
    // Selecting a shape shows its colour and sizes in the style bar.
    const id = selected;
    untrack(() => {
      const s = id ? findShape(doc, id) : undefined;
      if (s) style = styleFrom(s, style);
    });
  });

  $effect(() => {
    if (init && viewW > 0 && viewH > 0 && !fitted) {
      fitted = true;
      fitView();
    }
  });

  function draw() {
    if (!canvas || !base || !init) return;
    const dpr = window.devicePixelRatio || 1;
    const w = Math.max(1, Math.round(viewW * dpr));
    const h = Math.max(1, Math.round(viewH * dpr));
    if (canvas.width !== w || canvas.height !== h) {
      canvas.width = w;
      canvas.height = h;
    }
    const ctx = canvas.getContext('2d')!;
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.clearRect(0, 0, w, h);
    let shown = preview(doc, gesture);
    if (text?.id) shown = removeShape(shown, text.id);
    // The canvas sheet: the image plus whatever annotations reach past it.
    const box = canvasBox(shown);
    // With added captures the layout speaks for itself: no capture edge.
    const extended =
      !shown.shapes.some(isImage) && (box.x < 0 || box.y < 0 || box.width > init.width || box.height > init.height);
    const sheetRect = deviceRect(box, dpr);
    drawSheet(ctx, sheetRect, shown.background ?? checkerFill(ctx, dpr), themeColor('--sheet-shadow', 'rgba(0,0,0,0.3)'), dpr);
    ctx.setTransform(dpr * view.zoom, 0, 0, dpr * view.zoom, dpr * view.panX, dpr * view.panY);
    // Crisp pixels when zoomed in, smooth when zoomed out.
    ctx.imageSmoothingEnabled = view.zoom * dpr < 2;
    drawPixels(ctx, pixels()!, shown);
    drawAnnotations(ctx, pixels()!, shown, scratch);
    // The live blur or spotlight, plus its outline while it is being drawn.
    const draft = draftOutline(gesture) ?? finding;
    if (draft) drawDraftOutline(ctx, draft, view.zoom);
    const crop = gesture.kind === 'crop' ? gesture.box : shown.crop;
    if (crop) drawCropShade(ctx, shown, crop, view.zoom);
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    if (extended) {
      // Where the capture ends, so the grown canvas reads as added space.
      const r = deviceRect(imageBox(shown), dpr);
      ctx.save();
      ctx.strokeStyle = themeColor('--image-edge', 'rgba(128,128,128,0.6)');
      ctx.lineWidth = 1;
      ctx.setLineDash([3 * dpr, 3 * dpr]);
      ctx.strokeRect(r.x + 0.5, r.y + 0.5, r.width - 1, r.height - 1);
      ctx.restore();
    }
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    const sel = selected ? findShape(shown, selected) : undefined;
    // Every tool can grab shapes, so the selection shows with every tool.
    if (sel && !text) drawSelection(ctx, sel, view);
  }

  /** The capture and the captures added to it (`null` until loaded). */
  function pixels(): Pixels | null {
    return base ? { base, parts, autoFill } : null;
  }

  /** The original capture's pixels, for erase colours (never the annotations). */
  function baseSource(): PixelSource | null {
    if (!base) return null;
    const ctx = base.getContext('2d')!;
    return { width: base.width, height: base.height, read: (b) => ctx.getImageData(b.x, b.y, b.width, b.height).data };
  }

  /** The capture's colour around `box`, for erase areas with an automatic fill. */
  function autoFill(box: Box): string {
    const key = `${box.x},${box.y},${box.width},${box.height}`;
    let color = fillCache.get(key);
    if (color === undefined) {
      const src = baseSource();
      color = (src && ringMedian(src, box)) || '#ffffff';
      if (fillCache.size > 256) fillCache.clear();
      fillCache.set(key, color);
    }
    return color;
  }

  /** An image-space box in whole device pixels. */
  function deviceRect(b: { x: number; y: number; width: number; height: number }, dpr: number) {
    const tl = toScreen(view, b.x, b.y);
    const br = toScreen(view, b.x + b.width, b.y + b.height);
    const x = Math.round(tl.x * dpr);
    const y = Math.round(tl.y * dpr);
    return { x, y, width: Math.round(br.x * dpr) - x, height: Math.round(br.y * dpr) - y };
  }

  function themeColor(name: string, fallback: string): string {
    return getComputedStyle(document.documentElement).getPropertyValue(name).trim() || fallback;
  }

  function checkerFill(ctx: CanvasRenderingContext2D, dpr: number): CanvasPattern | string {
    const light = themeColor('--checker-a', '#ffffff');
    const dark = themeColor('--checker-b', '#e3e5e8');
    const key = `${light}|${dark}|${dpr}`;
    if (checker?.key !== key) checker = { key, pattern: checkerPattern(ctx, Math.round(8 * dpr), light, dark) };
    return checker.pattern ?? light;
  }

  function apply(next: Doc) {
    hist = commit(hist, next);
  }

  /** A change from a control: `live` while a slider is dragged (no undo step),
   *  then one step from where the drag began. */
  function change(next: Doc, isLive = false) {
    if (isLive) {
      liveBase ??= doc;
      hist = live(hist, next);
    } else if (liveBase) {
      hist = commitFrom(hist, liveBase, next);
      liveBase = null;
    } else {
      apply(next);
    }
  }

  function fitView() {
    // Leave room for the style tray hanging over the top of the stage.
    if (init) view = fitBox(canvasBox(doc), viewW, viewH, 1 / density, { top: 64, side: 32 });
  }

  function local(e: MouseEvent): Point {
    const r = canvas!.getBoundingClientRect();
    return { x: e.clientX - r.x, y: e.clientY - r.y };
  }

  function onPointerDown(e: PointerEvent) {
    if (!base || !canvas) return;
    canvasOpen = false;
    addOpen = false;
    effectsOpen = false;
    if (text) {
      commitText();
      return;
    }
    const s = local(e);
    if (e.button === 1 || (e.button === 0 && spaceDown)) {
      panFrom = s;
      canvas.setPointerCapture(e.pointerId);
      return;
    }
    if (e.button !== 0) return;
    canvas.setPointerCapture(e.pointerId);
    const p = toImage(view, s.x, s.y);
    const tol = 6 / view.zoom;
    if (tool === 'picker') {
      pickColor(p);
      return;
    }
    const r = begin(doc, tool, style, p, selected, tol);
    selected = r.selected;
    if (r.doc) apply(r.doc);
    gesture = r.gesture;
    schedule();
  }

  function onPointerMove(e: PointerEvent) {
    const s = local(e);
    if (panFrom) {
      view = panBy(view, s.x - panFrom.x, s.y - panFrom.y);
      panFrom = s;
      return;
    }
    if (gesture.kind === 'idle') {
      const p = toImage(view, s.x, s.y);
      grabbable = canGrab(p);
      if (tool === 'picker' && !spaceDown) showLoupe(s, p);
      else loupe = null;
      return;
    }
    gesture = drag(gesture, toImage(view, s.x, s.y), e.shiftKey);
    schedule();
  }

  /** The magnifier next to the pointer `s` (stage CSS pixels) over image point `p`. */
  function showLoupe(s: Point, p: Point) {
    const px = pixels();
    const rgb = sampleAt(p);
    if (!px || !rgb || !loupeCanvas) {
      loupe = null;
      return;
    }
    const { sx, sy, cells } = loupeCells(p);
    loupeSource.width = cells;
    loupeSource.height = cells;
    const src = loupeSource.getContext('2d')!;
    src.setTransform(1, 0, 0, 1, 0, 0);
    src.clearRect(0, 0, cells, cells);
    src.setTransform(1, 0, 0, 1, -sx, -sy);
    drawPixels(src, px, doc);
    const dpr = window.devicePixelRatio || 1;
    const size = cells * LOUPE_ZOOM;
    loupeCanvas.width = Math.round(size * dpr);
    loupeCanvas.height = Math.round(size * dpr);
    const ctx = loupeCanvas.getContext('2d')!;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.fillStyle = '#808080';
    ctx.fillRect(0, 0, size, size);
    ctx.imageSmoothingEnabled = false;
    ctx.drawImage(loupeSource, 0, 0, size, size);
    // The pixel that a click picks.
    const mid = Math.floor(cells / 2) * LOUPE_ZOOM;
    ctx.lineWidth = 1;
    ctx.strokeStyle = '#000000';
    ctx.strokeRect(mid - 0.5, mid - 0.5, LOUPE_ZOOM + 1, LOUPE_ZOOM + 1);
    ctx.strokeStyle = '#ffffff';
    ctx.strokeRect(mid + 0.5, mid + 0.5, LOUPE_ZOOM - 1, LOUPE_ZOOM - 1);
    const at = loupePlacement(s, size, { width: viewW, height: viewH });
    loupe = { x: at.left, y: at.top, hex: toHex(...rgb).toUpperCase() };
  }

  /** Copy the picked colour as Settings › Capture says (HEX or RGB). */
  async function copyColor() {
    const format = await api.colorFormat().catch(() => 'hex' as const);
    const value = colorValue(style.color, format);
    if (!value) return;
    try {
      await api.copyText(value);
      message = t('editor.colorCopied', { color: value });
      colorCopied = true;
      window.clearTimeout(colorCopiedTimer);
      colorCopiedTimer = window.setTimeout(() => (colorCopied = false), 1200);
    } catch (err) {
      message = t('common.failed', { reason: String(err) });
    }
  }

  function canGrab(p: Point): boolean {
    if (tool === 'crop' || tool === 'picker' || tool === 'text' || text) return false;
    const tol = 6 / view.zoom;
    const sel = selected ? findShape(doc, selected) : undefined;
    return (sel !== undefined && handleHit(sel, p, tol) !== null) || hitTest(doc, p, tol) !== null;
  }

  function onPointerUp() {
    if (panFrom) {
      panFrom = null;
      return;
    }
    if (gesture.kind === 'text') {
      // On release, after the press has moved focus to the page, so the new
      // box keeps the focus it is given.
      const { at, edit } = gesture;
      gesture = IDLE;
      const hit = edit ? findShape(doc, edit) : undefined;
      openText(at, hit?.kind === 'text' ? hit : undefined);
      return;
    }
    if (gesture.kind === 'idle') return;
    const eraseArea = textEraseArea(gesture);
    if (eraseArea) {
      gesture = IDLE;
      void eraseText(eraseArea);
      schedule();
      return;
    }
    const r = end(doc, gesture);
    gesture = IDLE;
    if (r) {
      apply(r.doc);
      selected = r.selected;
    }
    schedule();
  }

  /** "Erase text": find the text in `area` and fill each piece of it with the
   *  colour around it. Nothing is erased when no text is found. */
  async function eraseText(area: Box) {
    if (finding) return;
    const box = clampBox(area, imageBox(doc));
    if (!box) {
      message = t('editor.eraseText.outside');
      return;
    }
    if (!ocr.available) {
      message = ocr.message ?? t('editor.ocrUnavailable');
      return;
    }
    finding = box;
    message = t('editor.eraseText.finding');
    try {
      const found = await api.ocrBoxes(box);
      const src = baseSource();
      const spots = src ? eraseSpots(src, found, box) : [];
      if (spots.length === 0) {
        message = t('editor.eraseText.none');
        return;
      }
      const shape: Shape = { id: nextId(doc), kind: 'erasetext', box, spots };
      apply(addShape(doc, shape));
      selected = shape.id;
      message = t('editor.eraseText.done');
    } catch (err) {
      message = t('common.failed', { reason: String(err) });
    } finally {
      finding = null;
    }
  }

  function onDoubleClick(e: MouseEvent) {
    if (tool !== 'select' || !base) return;
    const s = local(e);
    const p = toImage(view, s.x, s.y);
    const id = hitTest(doc, p, 6 / view.zoom);
    const hit = id ? findShape(doc, id) : undefined;
    if (hit?.kind === 'text') openText(p, hit);
  }

  function onWheel(e: WheelEvent) {
    e.preventDefault();
    const s = local(e);
    if (e.ctrlKey || e.metaKey) view = zoomAt(view, Math.exp(-e.deltaY * 0.01), s.x, s.y);
    else view = panBy(view, -e.deltaX, -e.deltaY);
  }

  function measureText(value: string, fontSize: number) {
    measureCtx.font = fontFor(fontSize);
    return layoutText(value, fontSize, (line) => measureCtx.measureText(line).width);
  }

  function openText(at: Point, existing?: TextShape) {
    selected = existing?.id ?? null;
    text = existing
      ? { id: existing.id, at: { x: existing.box.x, y: existing.box.y }, value: existing.text, color: existing.color, fontSize: existing.fontSize }
      : { id: null, at, value: '', color: style.color, fontSize: style.fontSize };
    queueMicrotask(() => textArea?.focus());
  }

  function commitText() {
    const edit = text;
    if (!edit) return;
    text = null;
    const value = edit.value.replace(/\s+$/, '');
    if (!value) {
      if (edit.id) apply(removeShape(doc, edit.id));
      selected = null;
      return;
    }
    const lay = measureText(value, edit.fontSize);
    const shape: Shape = {
      id: edit.id ?? nextId(doc),
      kind: 'text',
      box: { x: edit.at.x, y: edit.at.y, width: lay.width, height: lay.height },
      text: value,
      color: edit.color,
      fontSize: edit.fontSize,
    };
    apply(edit.id ? replaceShape(doc, shape) : addShape(doc, shape));
    selected = shape.id;
  }

  function setStyle(patch: Partial<Style>, isLive = false) {
    style = { ...style, ...patch };
    const owner = selectedShape && selectedShape.kind !== 'image' ? toolFor(selectedShape.kind) : tool;
    toolMemory = remember(toolMemory, owner, patch);
    if (text) {
      if (patch.color) text.color = patch.color;
      if (patch.fontSize) text.fontSize = patch.fontSize;
    }
    const current = selectedShape;
    if (!current) {
      if (liveBase && !isLive) change(doc);
      return;
    }
    const shapePatch =
      current.kind === 'highlighter' && patch.width !== undefined ? { ...patch, width: patch.width * HIGHLIGHTER_FACTOR } : patch;
    let next = applyStyle(current, shapePatch);
    if (next.kind === 'text') {
      const lay = measureText(next.text, next.fontSize);
      next = { ...next, box: { ...next.box, width: lay.width, height: lay.height } };
    }
    const changed = JSON.stringify(next) !== JSON.stringify(current);
    change(changed ? replaceShape(doc, next) : doc, isLive);
    // A blur area keeps its strength when its mode changes: show it.
    if (next.kind === 'blur') style = styleFrom(next, style);
  }

  /** `[` / `]`: the stroke, the text size for text and steps, or the strength
   *  of blur and pixelate. */
  function stepSize(dir: 1 | -1) {
    const kind = selectedShape?.kind ?? tool;
    if (kind === 'text' || kind === 'step') setStyle({ fontSize: stepValue(style.fontSize, dir, FONT_RANGE) });
    else if (toolFor(kind) === 'blur') {
      if (style.effect === 'blur') setStyle({ blurRadius: stepValue(style.blurRadius, dir, BLUR_RANGE) });
      else if (style.effect === 'pixelate') setStyle({ pixelSize: stepValue(style.pixelSize, dir, PIXEL_RANGE) });
    } else setStyle({ width: stepValue(style.width, dir, WIDTH_RANGE) });
  }

  /** The effects tool drawing `mode` (menu, shortcut). Leaves shapes as they are. */
  function chooseEffect(mode: EffectMode) {
    effectsOpen = false;
    setTool('blur');
    if (selectedShape && toolFor(selectedShape.kind) === 'blur') selected = null;
    style = { ...style, effect: mode };
  }

  function setTool(next: Tool) {
    effectsOpen = false;
    commitText();
    if (next !== tool) style = recall(toolMemory, next, style, defaults);
    tool = next;
    message = '';
  }

  /** The pixel shown at `p`: the topmost added capture there, else the capture. */
  function sampleAt(p: Point): [number, number, number] | null {
    if (!base) return null;
    for (let i = doc.shapes.length - 1; i >= 0; i -= 1) {
      const s = doc.shapes[i];
      const source = s.kind === 'image' ? parts.get(s.part) : undefined;
      if (s.kind !== 'image' || !source) continue;
      const { x, y, width, height } = s.box;
      if (p.x < x || p.y < y || p.x >= x + width || p.y >= y + height) continue;
      const px = Math.min(s.pw - 1, Math.floor(((p.x - x) / width) * s.pw));
      const py = Math.min(s.ph - 1, Math.floor(((p.y - y) / height) * s.ph));
      const [r, g, b] = source.getContext('2d')!.getImageData(px, py, 1, 1).data;
      return [r, g, b];
    }
    if (p.x < 0 || p.y < 0 || p.x >= base.width || p.y >= base.height) return null;
    const [r, g, b] = base.getContext('2d')!.getImageData(Math.floor(p.x), Math.floor(p.y), 1, 1).data;
    return [r, g, b];
  }

  function pickColor(p: Point) {
    const rgb = sampleAt(p);
    if (!rgb) return;
    const color = toHex(...rgb);
    setStyle({ color });
    message = t('editor.picked', { color });
  }

  function run(cmd: Command) {
    switch (cmd.kind) {
      case 'tool':
        if (cmd.tool === 'blur') chooseEffect(effectKey(tool, style.effect));
        else setTool(cmd.tool);
        break;
      case 'undo':
        if (canUndo(hist)) {
          hist = undo(hist);
          selected = null;
        }
        break;
      case 'redo':
        if (canRedo(hist)) {
          hist = redo(hist);
          selected = null;
        }
        break;
      case 'copy':
      case 'save':
      case 'saveAs':
        void act(cmd.kind);
        break;
      case 'delete':
        if (selected) {
          apply(removeShape(doc, selected));
          selected = null;
        }
        break;
      case 'zoomIn':
        view = zoomAt(view, 1.25, viewW / 2, viewH / 2);
        break;
      case 'zoomOut':
        view = zoomAt(view, 0.8, viewW / 2, viewH / 2);
        break;
      case 'zoomFit':
        fitView();
        break;
      case 'zoomActual':
        if (init) view = centerBox(1 / density, canvasBox(doc), viewW, viewH);
        break;
      case 'escape':
        switch (escapeStep({ editingText: text !== null, gesture: gesture.kind !== 'idle', selected: selected !== null })) {
          case 'finishText':
            commitText();
            break;
          case 'cancelGesture':
            gesture = IDLE;
            schedule();
            break;
          case 'deselect':
            selected = null;
            break;
          case 'close':
            if (effectsOpen) effectsOpen = false;
            else if (canvasOpen) canvasOpen = false;
            else void requestClose();
            break;
        }
        break;
      case 'close':
        void requestClose();
        break;
      case 'smaller':
        stepSize(-1);
        break;
      case 'larger':
        stepSize(1);
        break;
      case 'addCapture':
        void addCapture('region');
        break;
    }
  }

  /** Hide the editor, capture, and place the result next to the content
   *  (`onPartAdded`). Esc in the capture brings the editor back unchanged. */
  async function addCapture(mode: api.AddMode) {
    addOpen = false;
    if (busy || closing || adding || !base) return;
    commitText();
    gesture = IDLE;
    adding = true;
    message = '';
    try {
      await api.addCapture(mode);
    } catch (err) {
      message = t('common.failed', { reason: String(err) });
    } finally {
      adding = false;
    }
  }

  async function placePart(part: api.PartInit) {
    try {
      parts.set(part.key, await loadRgba(part.url, part.width, part.height));
    } catch {
      message = t('editor.add.failed');
      return;
    }
    const added = addImage(doc, part.key, part.width, part.height, part.scale);
    apply(added.doc);
    selected = added.id;
    message = t('editor.add.added');
    fitView();
  }

  function onKeyDown(e: KeyboardEvent) {
    if (confirmDelete) return;
    const target = e.target as HTMLElement | null;
    if ((canvasOpen || addOpen || effectsOpen) && e.key === 'Escape') {
      e.preventDefault();
      canvasOpen = false;
      addOpen = false;
      effectsOpen = false;
      return;
    }
    if (target?.closest('textarea, input, select')) {
      if (text && e.key === 'Escape') {
        e.preventDefault();
        commitText();
      }
      return;
    }
    if (e.code === 'Space') {
      spaceDown = true;
      e.preventDefault();
      return;
    }
    const cmd = commandFor(e, isMac);
    if (!cmd) return;
    e.preventDefault();
    run(cmd);
  }

  function onKeyUp(e: KeyboardEvent) {
    if (e.code === 'Space') spaceDown = false;
  }

  function replyText(r: api.SaveReply): string {
    if (r.status === 'saved') return t('editor.saved');
    if (r.status === 'no_folder') return t('editor.notSavedNoFolder');
    return '';
  }

  async function act(action: api.EditorAction) {
    if (busy || !base) return;
    if (action === 'delete') {
      confirmDelete = true;
      return;
    }
    commitText();
    busy = true;
    message = action === 'reveal' ? '' : t('editor.working');
    try {
      switch (action) {
        case 'copy':
          await api.copyPng(await flattenPng(doc, pixels()!));
          message = t('editor.copied');
          break;
        case 'save':
        case 'saveAs': {
          const saving = doc;
          const reply = await (action === 'save' ? api.save : api.saveAs)(await flattenPng(saving, pixels()!));
          if (reply.status === 'saved') savedDoc = saving;
          message = replyText(reply);
          break;
        }
        case 'pin':
          await api.pin(await flattenPng(doc, pixels()!));
          message = t('editor.pinned');
          break;
        case 'reveal':
          await api.reveal();
          break;
      }
    } catch (err) {
      message = t('common.failed', { reason: String(err) });
    } finally {
      busy = false;
    }
  }

  async function deleteCapture() {
    confirmDelete = false;
    closing = true;
    deleted = true;
    try {
      await api.remove();
    } catch (err) {
      closing = false;
      deleted = false;
      message = t('common.failed', { reason: String(err) });
    }
  }

  /** Esc, Cmd/Ctrl+W and the close button: keep the capture (copy, and save
   * unless saved unchanged; Rust toasts the result), store edits, close. */
  async function requestClose() {
    if (closing) return;
    closing = true;
    commitText();
    gesture = IDLE;
    window.clearTimeout(notesTimer);
    // Let a Save in flight finish so its file is replaced, not duplicated.
    while (busy) await new Promise((resolve) => setTimeout(resolve, 50));
    const plan = closePlan({ deleted, savedDoc, doc });
    if (base && plan.copy) {
      try {
        await api.keep(await flattenPng(doc, pixels()!), plan.save);
      } catch (err) {
        closing = false;
        message = t('common.failed', { reason: String(err) });
        return;
      }
    }
    try {
      await api.close(isEmpty(doc) ? null : serialize(doc), notes, partsInUse(doc));
    } catch {
      closing = false;
      message = t('editor.closeFailed');
    }
  }

  /** OCR of the crop or the whole image; with added captures, of the flattened
   *  pixels (captures only, no annotations) so their text is found too. */
  async function recognize(): Promise<string> {
    const px = pixels();
    if (px && doc.shapes.some(isImage)) {
      const pixelsOnly = { ...doc, shapes: doc.shapes.filter(isImage), background: null };
      return api.ocrRecognizePng(await flattenPng(pixelsOnly, px, { annotations: false }));
    }
    return api.ocrRecognize(doc.crop && intersect(doc.crop, imageBox(doc)));
  }

  function onNotes(value: string) {
    notes = value;
    window.clearTimeout(notesTimer);
    notesTimer = window.setTimeout(() => {
      api.setNotes(notes).catch(() => {});
    }, 800);
  }

  async function load() {
    try {
      const i = await api.init();
      if (!i) {
        failed = true;
        return;
      }
      base = await loadRgba(i.imageUrl, i.width, i.height);
      // Added captures whose pixels cannot be loaded are left out.
      await Promise.all(
        i.parts.map((p) =>
          loadRgba(p.url, p.width, p.height).then(
            (c) => void parts.set(p.key, c),
            () => undefined,
          ),
        ),
      );
      let stored = keepParts(parseDoc(i.annotations, i.width, i.height), new Set(parts.keys()));
      if (stored.scale === null && i.scale !== null) stored = { ...stored, scale: i.scale };
      hist = start(stored);
      if (i.saved) savedDoc = hist.present;
      notes = i.notes;
      init = lateHistory === undefined ? i : { ...i, historyId: lateHistory };
      ocr = await api.ocrStatus().catch(() => ({ available: false, message: null }));
    } catch {
      failed = true;
    }
  }

  onMount(() => {
    void load();
    const unlisten = api.onCloseRequested(() => void requestClose());
    const unlistenHistory = api.onHistory((historyId) => {
      lateHistory = historyId;
      if (init) init = { ...init, historyId };
    });
    const unlistenPart = api.onPartAdded((part) => void placePart(part));
    const wheel = (e: WheelEvent) => onWheel(e);
    const target = canvas;
    target?.addEventListener('wheel', wheel, { passive: false });
    return () => {
      void unlisten.then((f) => f());
      void unlistenHistory.then((f) => f());
      void unlistenPart.then((f) => f());
      target?.removeEventListener('wheel', wheel);
    };
  });
</script>

<svelte:window onkeydown={onKeyDown} onkeyup={onKeyUp} onblur={() => (spaceDown = false)} />

<div class="editor" class:panel-open={panelOpen}>
  <Toolbar
    {tool}
    {busy}
    canUndo={canUndo(hist)}
    canRedo={canRedo(hist)}
    {panelOpen}
    {isMac}
    onTool={setTool}
    onUndo={() => run({ kind: 'undo' })}
    onRedo={() => run({ kind: 'redo' })}
    onAction={(a) => void act(a)}
    onTogglePanel={() => (panelOpen = !panelOpen)}
    {addOpen}
    onToggleAdd={() => {
      addOpen = !addOpen;
      effectsOpen = false;
    }}
    onAdd={(mode) => void addCapture(mode)}
    effect={style.effect}
    {effectsOpen}
    onToggleEffects={() => {
      effectsOpen = !effectsOpen;
      addOpen = false;
    }}
    onEffect={chooseEffect}
  />
  <div class="work">
  <div class="jaw">
    <StyleBar
      {tool}
      {style}
      selected={selectedShape}
      hasCrop={doc.crop !== null}
      {density}
      onStyle={setStyle}
      onPickEffect={chooseEffect}
      onResetCrop={() => apply(setCrop(doc, null))}
      {colorCopied}
      onCopyColor={() => void copyColor()}
    />
  </div>
  <div class="stage" dir="ltr" bind:clientWidth={viewW} bind:clientHeight={viewH}>
    <canvas
      bind:this={canvas}
      class="canvas"
      class:pan={spaceDown}
      class:grab={grabbable && !spaceDown}
      data-tool={tool}
      onpointerdown={onPointerDown}
      onpointermove={onPointerMove}
      onpointerup={onPointerUp}
      onpointercancel={onPointerUp}
      onpointerleave={() => (loupe = null)}
      ondblclick={onDoubleClick}
    ></canvas>
    <div
      class="loupe"
      class:shown={loupe !== null && tool === 'picker'}
      aria-hidden="true"
      style:transform={loupe ? `translate(${loupe.x}px, ${loupe.y}px)` : undefined}
    >
      <canvas bind:this={loupeCanvas} style:inline-size="{LOUPE_CELLS * LOUPE_ZOOM}px" style:block-size="{LOUPE_CELLS * LOUPE_ZOOM}px"></canvas>
      <span class="loupe-hex">{loupe?.hex ?? ''}</span>
    </div>
    {#if text}
      {@const pos = toScreen(view, text.at.x, text.at.y)}
      {@const lay = measureText(text.value || ' ', text.fontSize)}
      <textarea
        bind:this={textArea}
        bind:value={text.value}
        class="text-edit"
        rows={lay.lines.length}
        placeholder={t('editor.textPlaceholder')}
        style="transform: translate({pos.x}px, {pos.y}px); inline-size: {Math.max(120, lay.width * view.zoom + 24)}px; font: 600 {text.fontSize * view.zoom}px/1.25 {FONT_FAMILY}; color: {text.color};"
        onblur={commitText}
      ></textarea>
    {/if}
    {#if failed}
      <p class="state error">{t('editor.failed')}</p>
    {:else if !init}
      <p class="state muted">{t('common.loading')}</p>
    {/if}
  </div>
  </div>
  {#if panelOpen}
    <SidePanel
      {notes}
      historyOn={init?.historyId != null}
      {ocr}
      {onNotes}
      onRecognize={recognize}
      onCopyText={(value) => api.copyText(value)}
    />
  {/if}
  <footer class="status">
    {#if init}
      {@const box = doc.crop ?? sheet}
      {@const k = outputScale(doc)}
      {@const out = { width: Math.round(box.width * k), height: Math.round(box.height * k) }}
      <CanvasControl
        open={canvasOpen}
        background={doc.background}
        padding={doc.padding}
        onToggle={() => (canvasOpen = !canvasOpen)}
        onBackground={(bg) => change(setBackground(doc, bg))}
        onPadding={(p, isLive) => change(setPadding(doc, p), isLive)}
      />
      <span class="readout" use:tooltip={{ label: t('editor.status.outputTitle'), side: 'above' }}>{t('editor.status.size', { width: out.width, height: out.height })}</span>
      {#if out.width !== init.width || out.height !== init.height}
        <span class="readout muted">{t('editor.status.image', { width: init.width, height: init.height })}</span>
      {/if}
    {/if}
    <span class="message" class:muted={!message} role="status">{message || t('editor.status.escHint')}</span>
    {#if init}
      <div class="zoom">
        <IconButton icon="minus" label={t('editor.zoomOut')} keys={isMac ? '⌘−' : 'Ctrl+−'} tip="above" onclick={() => run({ kind: 'zoomOut' })} />
        <button
          class="pct"
          type="button"
          onclick={() => run({ kind: 'zoomActual' })}
          use:tooltip={{ label: t('editor.zoomActual'), keys: isMac ? '⌘1' : 'Ctrl+1', side: 'above' }}
        >
          {t('editor.status.zoom', { zoom: Math.round(view.zoom * density * 100) })}
        </button>
        <IconButton icon="plus" label={t('editor.zoomIn')} keys={isMac ? '⌘+' : 'Ctrl++'} tip="above" onclick={() => run({ kind: 'zoomIn' })} />
        <IconButton icon="fit" label={t('editor.zoomFit')} keys={isMac ? '⌘0' : 'Ctrl+0'} tip="above" onclick={() => run({ kind: 'zoomFit' })} />
      </div>
    {/if}
  </footer>
</div>

<ConfirmDialog
  open={confirmDelete}
  title={t('editor.deleteTitle')}
  message={init?.historyId != null ? t('editor.deleteMessage') : t('editor.deleteMessageNoHistory')}
  confirmLabel={t('common.delete')}
  danger
  onconfirm={() => void deleteCapture()}
  oncancel={() => (confirmDelete = false)}
/>

<style>
  .editor {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    grid-template-rows: auto minmax(0, 1fr) auto;
    block-size: 100%;
    background: var(--canvas);
  }

  .work {
    position: relative;
    min-block-size: 0;
    display: grid;
  }

  /* The style tray hangs from the toolbar, centred over the stage. */
  .jaw {
    position: absolute;
    inset-block-start: -1px;
    inset-inline: 0;
    z-index: 11;
    display: flex;
    justify-content: center;
    pointer-events: none;
  }

  .jaw > :global(*) {
    pointer-events: auto;
  }

  .editor.panel-open {
    grid-template-columns: minmax(0, 1fr) 280px;
  }

  .stage {
    position: relative;
    overflow: hidden;
    background: var(--canvas);
    transition: background-color 160ms ease;
  }

  .canvas {
    position: absolute;
    inset: 0;
    display: block;
    inline-size: 100%;
    block-size: 100%;
    cursor: crosshair;
    touch-action: none;
  }

  .canvas[data-tool='select'] {
    cursor: default;
  }

  .canvas[data-tool='text'] {
    cursor: text;
  }

  .canvas.pan {
    cursor: grab;
  }

  .canvas.grab {
    cursor: move;
  }

  .loupe {
    position: absolute;
    inset-block-start: 0;
    inset-inline-start: 0;
    z-index: 5;
    display: none;
    flex-direction: column;
    align-items: center;
    gap: 4px;
    pointer-events: none;
  }

  .loupe.shown {
    display: flex;
  }

  .loupe canvas {
    display: block;
    border: 2px solid #ffffff;
    border-radius: 6px;
    box-shadow: 0 2px 10px rgb(0 0 0 / 0.35);
  }

  .loupe-hex {
    padding-block: 1px;
    padding-inline: 6px;
    border-radius: 4px;
    background: var(--tip-bg);
    color: var(--tip-text);
    font-family: var(--mono);
    font-size: 11px;
  }

  .text-edit {
    position: absolute;
    inset-block-start: 0;
    inset-inline-start: 0;
    min-block-size: 0;
    margin: 0;
    padding: 0;
    border: 1px dashed var(--accent);
    border-radius: 0;
    background: transparent;
    resize: none;
    overflow: hidden;
    outline: none;
    white-space: pre;
  }

  .state {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
  }

  .status {
    grid-column: 1 / -1;
    display: flex;
    align-items: center;
    gap: 12px;
    min-block-size: 32px;
    padding-block: 2px;
    padding-inline: 8px;
    border-block-start: 1px solid var(--border);
    background: var(--surface);
    color: var(--text);
    font-size: 12px;
    transition: background-color 160ms ease;
  }

  .readout {
    font-family: var(--mono);
    font-size: 12px;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }

  .message {
    flex: 1;
    min-inline-size: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    text-align: center;
  }

  .zoom {
    display: flex;
    align-items: center;
    gap: 0;
  }

  .zoom :global(.ib) {
    inline-size: 26px;
    min-inline-size: 26px;
    block-size: 26px;
    min-block-size: 26px;
  }

  .pct {
    min-inline-size: 56px;
    min-block-size: 26px;
    padding-inline: 6px;
    border: none;
    border-radius: 6px;
    background: transparent;
    font-family: var(--mono);
    font-size: 12px;
    font-variant-numeric: tabular-nums;
  }

  @media (prefers-reduced-motion: reduce) {
    .stage,
    .status {
      transition: none;
    }
  }
</style>
