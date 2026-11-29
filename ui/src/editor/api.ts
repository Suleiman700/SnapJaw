// The editor's IPC (app/src/editor.rs, clip.rs, ocr.rs, pin.rs). The doc is always the
// calling window's own; PNG bytes travel as the raw request body.

import { invoke } from '@tauri-apps/api/core';
import type { UnlistenFn } from '@tauri-apps/api/event';
import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow';
import type { ColorFormat } from '../overlay/types';
import type { Box } from './model/types';

/** Pixels of a capture added to this one (raw RGBA over `url`). */
export interface PartInit {
  /** The number image elements use (`part`). */
  key: number;
  width: number;
  height: number;
  url: string;
  /** Pixels per desktop unit, when known. */
  scale: number | null;
}

export interface EditorInit {
  width: number;
  height: number;
  imageUrl: string;
  historyId: number | null;
  annotations: string | null;
  notes: string;
  saved: boolean;
  /** The capture's pixels per desktop unit, when known. */
  scale: number | null;
  /** Captures added to this one that are available. */
  parts: PartInit[];
}

/** What "Add capture" captures (each a normal capture with its usual freeze rule). */
export type AddMode = 'region' | 'window' | 'screen' | 'allScreens';

export type SaveReply = { status: 'saved' } | { status: 'no_folder' } | { status: 'cancelled' };

export interface OcrStatus {
  available: boolean;
  /** Why OCR is unavailable and what to do (from Rust). */
  message: string | null;
}

export type EditorAction = 'copy' | 'save' | 'saveAs' | 'pin' | 'reveal' | 'delete';

export const init = () => invoke<EditorInit | null>('editor_init');
export const copyPng = (png: Uint8Array) => invoke<void>('copy_png', png);
export const save = (png: Uint8Array) => invoke<SaveReply>('editor_save', png);
export const saveAs = (png: Uint8Array) => invoke<SaveReply>('editor_save_as', png);
export const reveal = () => invoke<void>('editor_reveal');
export const remove = () => invoke<void>('editor_delete');
export const setNotes = (notes: string) => invoke<void>('editor_set_notes', { notes });
/** `parts`: the added captures the document shows; the history keeps only these. */
export const close = (annotations: string | null, notes: string, parts: number[]) => invoke<void>('editor_close', { annotations, notes, parts });
/** Hide the editor and run a capture whose result is added to this document
 *  (`onPartAdded`); Esc in the capture brings the editor back unchanged. */
export const addCapture = (mode: AddMode) => invoke<void>('editor_add_capture', { mode });
export const ocrStatus = () => invoke<OcrStatus>('ocr_status');
export const ocrRecognize = (area: Box | null) => invoke<string>('ocr_recognize', { area });
/** Where the text is in `area` of the capture (image pixels; word or line boxes). */
export const ocrBoxes = (area: Box) => invoke<Box[]>('ocr_boxes', { area });
/** Recognise text in a flattened PNG (a document with added captures). */
export const ocrRecognizePng = (png: Uint8Array) => invoke<string>('ocr_recognize_png', png);
export const copyText = (text: string) => invoke<void>('copy_text', { text });
/** What the colour picker copies (Settings › Capture). */
export const colorFormat = () =>
  invoke<{ capture: { color_format: ColorFormat } }>('get_settings').then((s) => s.capture.color_format);
/** Closing keeps the capture: copy it and, if `save`, save it; Rust toasts the result. */
export const keep = (png: Uint8Array, save: boolean) => invoke<void>('editor_keep', png, { headers: { 'x-snapjaw-save': save ? '1' : '0' } });
export const pin = (png: Uint8Array) => invoke<void>('editor_pin', png);

/** A fresh capture's history entry was written after the editor opened. */
export function onHistory(handler: (historyId: number | null) => void): Promise<UnlistenFn> {
  return getCurrentWebviewWindow().listen<number | null>('editor:history', (e) => handler(e.payload));
}

export function onCloseRequested(handler: () => void): Promise<UnlistenFn> {
  return getCurrentWebviewWindow().listen('editor:close-requested', () => handler());
}

/** A capture made with "Add capture" is ready to be placed in this document. */
export function onPartAdded(handler: (part: PartInit) => void): Promise<UnlistenFn> {
  return getCurrentWebviewWindow().listen<PartInit>('editor:part-added', (e) => handler(e.payload));
}
