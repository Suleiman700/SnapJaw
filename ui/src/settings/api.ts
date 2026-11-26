import { invoke } from '@tauri-apps/api/core';
import type { HistoryStats } from '../history/api';
import type { HotkeyAction, HotkeyBinding, ImageFormat, Settings } from '../lib/settings-types';
import type { HotkeyIssue, HotkeyStatus } from './hotkeys';

export type { HistoryStats };

/** The History window is deferred. Mirrors `HISTORY_WINDOW_READY` in
 *  `app/src/history_view.rs`; set both to `true` when it lands. */
export const HISTORY_WINDOW_READY = false;

export interface LocationInfo {
  path: string;
  isDefault: boolean;
}

export interface FolderInfo {
  hasHistory: boolean;
  isCurrent: boolean;
}

export interface LocationChange {
  settings: Settings;
  moved: { captures: number; bytes: number; leftBehind: number } | null;
  notice: string | null;
}

export interface PermissionStatus {
  required: boolean;
  screenRecording: boolean;
  accessibility: boolean;
}

export type PermissionKind = 'screen_recording' | 'accessibility';

export const getSettings = () => invoke<Settings>('get_settings');
export const saveSettings = (settings: Settings) => invoke<void>('save_settings', { settings });
export const hotkeyStatus = () => invoke<Partial<Record<HotkeyAction, HotkeyStatus>>>('hotkey_status');
export const pickFolder = (title: string) => invoke<string | null>('pick_folder', { title });
export const filenamePreview = (pattern: string, format: ImageFormat) => invoke<string>('filename_preview', { pattern, format });
export const hotkeyCheck = (bindings: HotkeyBinding[]) => invoke<HotkeyIssue[]>('hotkey_check', { bindings });
export const acceleratorCheck = (text: string) => invoke<string>('accelerator_check', { text });
export const defaultHotkeys = () => invoke<HotkeyBinding[]>('default_hotkeys');
export const hotkeysSuspend = (suspended: boolean) => invoke<void>('hotkeys_suspend', { suspended });
export const historyLocation = () => invoke<LocationInfo>('history_location');
export const inspectHistoryFolder = (path: string | null) => invoke<FolderInfo>('inspect_history_folder', { path });
export const changeHistoryLocation = (target: string | null, mode: 'move' | 'fresh') =>
  invoke<LocationChange>('change_history_location', { target, mode });
export const historyStats = () => invoke<HistoryStats>('history_stats');
export const historyClear = (includeStarred: boolean) => invoke<number>('history_clear', { includeStarred });
export const openLogFolder = () => invoke<void>('open_log_folder');
export const permissionsStatus = () => invoke<PermissionStatus>('permissions_status');
export const openPermissionSettings = (kind: PermissionKind) => invoke<void>('open_permission_settings', { kind });
export const openHistory = () => invoke<void>('open_history');
