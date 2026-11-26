// Mirror of snapjaw_core::settings::Settings as JSON (snake_case, like serde).

import type { ThemeSetting } from './theme';

export type HotkeyAction =
  | 'capture_region'
  | 'capture_window'
  | 'capture_screen'
  | 'capture_all_screens'
  | 'scrolling_capture'
  | 'ocr'
  | 'color_picker'
  | 'ruler'
  | 'pin_last'
  | 'open_last'
  | 'open_history';

export const HOTKEY_ACTIONS: HotkeyAction[] = [
  'capture_region',
  'capture_window',
  'capture_screen',
  'capture_all_screens',
  'scrolling_capture',
  'ocr',
  'color_picker',
  'ruler',
  'pin_last',
  'open_last',
  'open_history',
];

export type AfterCapture = 'open_editor' | 'instant' | 'copy_with_preview' | 'pin';
export type ColorFormat = 'hex' | 'rgb';
export type GapFill = 'black' | 'transparent' | 'white';
export type MultiLayout = 'keep_positions' | 'stack_vertical' | 'stack_grid';
export type ImageFormat = 'png' | 'jpeg' | 'webp';
export type OutputResolution = 'native' | 'standard';
export type CaptureMode = 'region' | 'window' | 'screen' | 'all_screens' | 'multi' | 'scrolling';

export const CAPTURE_MODES: CaptureMode[] = ['region', 'window', 'screen', 'all_screens', 'multi', 'scrolling'];

export interface HotkeyBinding {
  action: HotkeyAction;
  accelerator: string | null;
  delay_secs: number;
  freeze: boolean | null;
  after_capture: AfterCapture | null;
}

export interface Settings {
  version: number;
  general: {
    launch_at_login: boolean;
    show_tray_icon: boolean;
    theme: ThemeSetting;
    language: string;
  };
  capture: {
    freeze: boolean;
    pause_media: boolean;
    multi_capture: boolean;
    gap_fill: GapFill;
    multi_layout: MultiLayout;
    stack_padding: number;
    show_cursor: boolean;
    magnifier_zoom: number;
    screen_confirm: boolean;
    color_format: ColorFormat;
  };
  hotkeys: HotkeyBinding[];
  output: {
    default_action: AfterCapture;
    copy_to_clipboard: boolean;
    save_to_file: boolean;
    save_folder: string | null;
    filename_pattern: string;
    format: ImageFormat;
    png_level: number;
    jpeg_quality: number;
    resolution: OutputResolution;
  };
  history: {
    enabled: boolean;
    location: string | null;
    max_age_days: number | null;
    max_size_mb: number | null;
  };
}
