// Mirrors `app/src/session.rs` (`OverlayInit`, `Selection`). Desktop units throughout.

export interface Rect {
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface IdRect extends Rect {
  id: number;
}

export type OverlayMode = 'region' | 'window' | 'screen';
export type Units = 'points' | 'physical';

export interface OverlayInit {
  sessionId: number;
  mode: OverlayMode;
  monitorId: number;
  bounds: IdRect;
  imageWidth: number;
  imageHeight: number;
  units: Units;
  frameUrl: string | null;
  windows: IdRect[];
  monitors: IdRect[];
  multi: boolean;
  magnifierZoom: number;
  /** Scrolling capture: one live area, with a hint until the drag starts. */
  scrolling: boolean;
}

export type Selection =
  | { kind: 'areas'; rects: Rect[] }
  | { kind: 'window'; id: number }
  | { kind: 'screen'; monitor_id: number };
