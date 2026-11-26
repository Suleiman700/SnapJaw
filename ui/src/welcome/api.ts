import { invoke } from '@tauri-apps/api/core';

export const finish = (saveFolder: string | null) => invoke<void>('welcome_finish', { saveFolder });
export const openSettings = () => invoke<void>('open_settings');
