import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import type { CaptureMode } from '../lib/settings-types';

/** Placeholder until the History window's `query.ts` lands (plan Task 3). */
export type HistoryQuery = Record<string, unknown>;

export interface HistoryItem {
  id: number;
  createdAt: number;
  mode: CaptureMode;
  width: number;
  height: number;
  starred: boolean;
  sizeBytes: number;
  edited: boolean;
  hasNotes: boolean;
  thumbUrl: string;
  imageUrl: string;
}

export interface HistoryPage {
  enabled: boolean;
  available: boolean;
  items: HistoryItem[];
  more: boolean;
}

export interface HistoryStats {
  enabled: boolean;
  count: number;
  bytes: number;
  maxBytes: number | null;
}

export const list = (query: HistoryQuery) => invoke<HistoryPage>('history_list', { query });
export const stats = () => invoke<HistoryStats>('history_stats');
export const setStarred = (id: number, starred: boolean) => invoke<void>('history_set_starred', { id, starred });
export const remove = (ids: number[]) => invoke<number>('history_delete', { ids });
export const clear = (includeStarred: boolean) => invoke<number>('history_clear', { includeStarred });
export const open = (id: number) => invoke<void>('history_open', { id });
export const copy = (id: number) => invoke<void>('history_copy', { id });
export const annotations = (id: number) => invoke<string | null>('history_annotations', { id });
export const copyPng = (png: Uint8Array) => invoke<void>('copy_png', png);

export function onChanged(handler: () => void): Promise<UnlistenFn> {
  return listen('history:changed', () => handler());
}
