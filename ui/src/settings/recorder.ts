import { modifierPreview, recordKey, type KeyEventLike, type Recorded } from './hotkeys';

/** A finished press: done, cancel, clear or reserved (recording goes on after reserved). */
export type RecordResult = Exclude<Recorded, { kind: 'pending' }>;

export interface RecordingHandlers {
  /** Modifiers held so far (empty when none). */
  preview(held: string): void;
  result(r: RecordResult): void;
}

/**
 * Listen for a shortcut on `target` (the window), in the capture phase.
 *
 * Listening on the clicked button is not enough: WKWebView (macOS) does not
 * focus a <button> on click, so its keydown handler never runs. The window
 * gets every key whatever has focus, and the capture phase runs before the
 * settings window's own shortcuts (Cmd+S).
 *
 * Returns a function that stops listening.
 */
export function startRecording(target: EventTarget, isMac: boolean, on: RecordingHandlers): () => void {
  let active = true;
  // The key that ended recording: its keyup must not click the focused button again.
  let lastCode: string | null = null;

  const swallow = (e: Event) => {
    e.preventDefault();
    e.stopPropagation();
  };

  const onDown = (ev: Event) => {
    if (!active) return;
    const e = ev as unknown as KeyEventLike & Event;
    swallow(e);
    const r = recordKey(e, isMac);
    if (r.kind === 'pending') {
      on.preview(modifierPreview(e, isMac));
      return;
    }
    if (r.kind !== 'reserved') {
      active = false;
      lastCode = e.code;
      target.removeEventListener('keydown', onDown, true);
    }
    on.result(r);
  };

  const onUp = (ev: Event) => {
    const e = ev as unknown as KeyEventLike & Event;
    if (active) {
      swallow(e);
      on.preview(modifierPreview(e, isMac));
    } else if (e.code === lastCode) {
      swallow(e);
      stop();
    }
  };

  function stop() {
    active = false;
    target.removeEventListener('keydown', onDown, true);
    target.removeEventListener('keyup', onUp, true);
  }

  target.addEventListener('keydown', onDown, true);
  target.addEventListener('keyup', onUp, true);
  return stop;
}
