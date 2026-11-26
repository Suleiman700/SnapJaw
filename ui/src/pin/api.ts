// The pin window's IPC (app/src/pin.rs). The pin is always the calling window's own.

import { invoke } from '@tauri-apps/api/core';
import { getCurrentWindow } from '@tauri-apps/api/window';

export interface PinInit {
  imageUrl: string;
  width: number;
  height: number;
  zoom: number;
}

export const init = () => invoke<PinInit | null>('pin_init');
/** Resize around the centre; resolves with the zoom Rust applied (clamped). */
export const zoomTo = (zoom: number) => invoke<number>('pin_zoom', { zoom });
export const edit = () => invoke<void>('pin_edit');
export const close = () => invoke<void>('pin_close');
export const startDrag = () => getCurrentWindow().startDragging();
