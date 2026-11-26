// Thin wrappers around the overlay's IPC (see app/src/commands.rs).

import { invoke } from '@tauri-apps/api/core';
import { emit, listen, type UnlistenFn } from '@tauri-apps/api/event';
import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow';
import type { Rgb } from './tools';
import type { OverlayInit, Rect, Selection } from './types';

export const overlayInit = () => invoke<OverlayInit | null>('overlay_init');
export const overlayReady = (sessionId: number) => invoke<void>('overlay_ready', { sessionId });
export const overlayFinish = (sessionId: number, selection: Selection) =>
  invoke<void>('overlay_finish', { sessionId, selection });
export const overlayCancel = () => invoke<void>('overlay_cancel');
export const overlayPickColor = (sessionId: number, color: Rgb, alternate: boolean) =>
  invoke<void>('overlay_pick_color', { sessionId, color, alternate });

/** Rust asks this overlay to start a new capture. */
export function onStart(handler: () => void): Promise<UnlistenFn> {
  return getCurrentWebviewWindow().listen('overlay:start', () => handler());
}

export interface SharedAreas {
  sessionId: number;
  monitorId: number;
  areas: Rect[];
  drag: Rect | null;
}

/** Mirror this overlay's areas to the other monitors' overlays. */
export const shareAreas = (payload: SharedAreas) => emit('overlay:areas', payload);

export function onAreas(handler: (p: SharedAreas) => void): Promise<UnlistenFn> {
  return listen<SharedAreas>('overlay:areas', (e) => handler(e.payload));
}

export const focusSelf = () => getCurrentWebviewWindow().setFocus();
