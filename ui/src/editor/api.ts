// The editor's IPC (app/src/editor.rs, clip.rs, ocr.rs, pin.rs). The doc is always the
// calling window's own; PNG bytes travel as the raw request body.

import { invoke } from '@tauri-apps/api/core';
import type { UnlistenFn } from '@tauri-apps/api/event';
import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow';
import type { Box } from './model/types';

export interface EditorInit {
  width: number;
  height: number;
  imageUrl: string;
  historyId: number | null;
  annotations: string | null;
  notes: string;
  saved: boolean;
}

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
export const close = (annotations: string | null, notes: string) => invoke<void>('editor_close', { annotations, notes });
export const ocrStatus = () => invoke<OcrStatus>('ocr_status');
export const ocrRecognize = (area: Box | null) => invoke<string>('ocr_recognize', { area });
export const copyText = (text: string) => invoke<void>('copy_text', { text });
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
