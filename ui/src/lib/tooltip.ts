// Our own tooltips: native `title` tips do not show reliably in the macOS
// webview. One floating element for the whole page, placed in viewport (physical)
// coordinates under or over its button, so it is RTL-safe and never clipped by
// toolbars or stacking contexts. Hover shows it after a short delay, keyboard
// focus at once; it is the button's accessible description.

export type TipSide = 'below' | 'above';

/** Space between the button and the tip, and the least space to the window edge. */
export const TIP_GAP = 8;
export const TIP_MARGIN = 4;
/** Hover delay before a tip shows. */
export const TIP_DELAY_MS = 400;

interface Rect {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

/** Where a `tip`-sized tooltip goes for an `anchor` button: centred on it on
 *  `side`, flipped when that side has no room, kept inside the viewport. */
export function tipPosition(
  anchor: Rect,
  tip: { width: number; height: number },
  viewport: { width: number; height: number },
  side: TipSide,
): { left: number; top: number; side: TipSide } {
  const below = anchor.bottom + TIP_GAP;
  const above = anchor.top - TIP_GAP - tip.height;
  let placed = side;
  if (side === 'below' && below + tip.height > viewport.height - TIP_MARGIN && above >= TIP_MARGIN) placed = 'above';
  if (side === 'above' && above < TIP_MARGIN) placed = 'below';
  const centre = (anchor.left + anchor.right) / 2;
  const maxLeft = Math.max(TIP_MARGIN, viewport.width - tip.width - TIP_MARGIN);
  const left = Math.round(Math.min(maxLeft, Math.max(TIP_MARGIN, centre - tip.width / 2)));
  return { left, top: Math.round(placed === 'below' ? below : above), side: placed };
}

export interface TipParams {
  label: string;
  /** Shortcut shown after the label, e.g. "A" or "⌘Z". */
  keys?: string;
  side?: TipSide;
}

let shared: HTMLDivElement | null = null;
let owner: HTMLElement | null = null;
let timer = 0;

function element(): HTMLDivElement {
  if (shared) return shared;
  const el = document.createElement('div');
  el.id = 'snapjaw-tooltip';
  el.setAttribute('role', 'tooltip');
  Object.assign(el.style, {
    position: 'fixed',
    zIndex: '1000',
    display: 'none',
    alignItems: 'center',
    gap: '8px',
    padding: '4px 8px',
    borderRadius: '6px',
    background: 'var(--tip-bg, #1f2328)',
    color: 'var(--tip-text, #ffffff)',
    font: '500 12px/1.3 var(--font, system-ui, sans-serif)',
    whiteSpace: 'nowrap',
    pointerEvents: 'none',
    boxShadow: '0 2px 8px rgb(0 0 0 / 0.25)',
  } satisfies Partial<CSSStyleDeclaration>);
  document.body.appendChild(el);
  shared = el;
  return el;
}

function fill(el: HTMLDivElement, p: TipParams): void {
  el.replaceChildren(document.createTextNode(p.label));
  if (p.keys) {
    const kbd = document.createElement('kbd');
    kbd.textContent = p.keys;
    Object.assign(kbd.style, {
      padding: '0 4px',
      borderRadius: '3px',
      background: 'color-mix(in srgb, currentColor 16%, transparent)',
      font: '11px var(--mono, ui-monospace, monospace)',
    } satisfies Partial<CSSStyleDeclaration>);
    el.appendChild(kbd);
  }
}

function show(node: HTMLElement, p: TipParams): void {
  const el = element();
  owner = node;
  fill(el, p);
  el.style.display = 'flex';
  el.style.visibility = 'hidden';
  const at = tipPosition(
    node.getBoundingClientRect(),
    { width: el.offsetWidth, height: el.offsetHeight },
    { width: window.innerWidth, height: window.innerHeight },
    p.side ?? 'below',
  );
  el.style.left = `${at.left}px`;
  el.style.top = `${at.top}px`;
  el.style.visibility = 'visible';
}

function hide(node: HTMLElement): void {
  window.clearTimeout(timer);
  if (owner !== node || !shared) return;
  shared.style.display = 'none';
  owner = null;
}

/** `use:tooltip={{ label, keys, side }}` on a button. */
export function tooltip(node: HTMLElement, params: TipParams) {
  let p = params;
  node.setAttribute('aria-describedby', 'snapjaw-tooltip');
  const enter = () => {
    window.clearTimeout(timer);
    timer = window.setTimeout(() => show(node, p), TIP_DELAY_MS);
  };
  const focus = () => {
    // Keyboard focus shows the tip at once; a click's focus does not.
    if (node.matches(':focus-visible')) show(node, p);
  };
  const leave = () => hide(node);
  const key = (e: KeyboardEvent) => {
    if (e.key === 'Escape') hide(node);
  };
  node.addEventListener('pointerenter', enter);
  node.addEventListener('pointerleave', leave);
  node.addEventListener('pointerdown', leave);
  node.addEventListener('focus', focus);
  node.addEventListener('blur', leave);
  node.addEventListener('keydown', key);
  return {
    update(next: TipParams) {
      p = next;
      if (owner === node && shared) show(node, p);
    },
    destroy() {
      hide(node);
      node.removeEventListener('pointerenter', enter);
      node.removeEventListener('pointerleave', leave);
      node.removeEventListener('pointerdown', leave);
      node.removeEventListener('focus', focus);
      node.removeEventListener('blur', leave);
      node.removeEventListener('keydown', key);
    },
  };
}
