import { invoke } from '@tauri-apps/api/core';
import type { UnlistenFn } from '@tauri-apps/api/event';
import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow';

export interface PreviewInit {
  thumbUrl: string;
  width: number;
  height: number;
}

export const init = () => invoke<PreviewInit | null>('preview_init');
export const open = () => invoke<void>('preview_open');
export const dismiss = () => invoke<void>('preview_dismiss');

export function onShow(handler: () => void): Promise<UnlistenFn> {
  return getCurrentWebviewWindow().listen('preview:show', () => handler());
}
