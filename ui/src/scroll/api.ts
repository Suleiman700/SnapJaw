// The scrolling capture control's IPC (see app/src/scrolling.rs).

import { invoke } from '@tauri-apps/api/core';
import type { UnlistenFn } from '@tauri-apps/api/event';
import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow';
import type { Progress } from './progress';

export const progress = () => invoke<Progress>('scroll_progress');
export const stop = () => invoke<void>('scroll_stop');
export const cancel = () => invoke<void>('scroll_cancel');

export function onProgress(handler: (p: Progress) => void): Promise<UnlistenFn> {
  return getCurrentWebviewWindow().listen<Progress>('scroll:progress', (e) => handler(e.payload));
}

/** A new capture started: the control is shown again. */
export function onStart(handler: () => void): Promise<UnlistenFn> {
  return getCurrentWebviewWindow().listen('scroll:start', () => handler());
}
