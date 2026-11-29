// Dev-only screenshot harness (never shipped: the app bundles ui/dist only).
// render.sh copies ui/dist to a temp folder and loads this script before each
// page's module, so the built UI runs in plain Chrome with Tauri's IPC mocked.
// Every pixel shown is drawn below by code: no real screen, apps or data.
//
// Query: ?scene=editor|settings|picker&theme=light|dark
(() => {
  const q = new URLSearchParams(location.search);
  const scene = q.get('scene') ?? 'editor';
  const theme = q.get('theme') ?? 'light';

  // ---- A synthetic "capture": a made-up dashboard drawn on a canvas ----------
  function sampleCapture(w, h) {
    const c = document.createElement('canvas');
    c.width = w;
    c.height = h;
    const g = c.getContext('2d');
    const s = w / 1400;
    g.scale(s, s);
    const font = (px, weight = 400) => `${weight} ${px}px -apple-system, "Helvetica Neue", Arial, sans-serif`;
    const round = (x, y, rw, rh, r, fill) => {
      g.beginPath();
      g.roundRect(x, y, rw, rh, r);
      g.fillStyle = fill;
      g.fill();
    };
    // Background
    const bg = g.createLinearGradient(0, 0, 1400, 900);
    bg.addColorStop(0, '#eef2f7');
    bg.addColorStop(1, '#e3e9f2');
    g.fillStyle = bg;
    g.fillRect(0, 0, 1400, 900);
    // Sidebar
    g.fillStyle = '#1e2633';
    g.fillRect(0, 0, 240, 900);
    round(28, 30, 36, 36, 9, '#4f8cff');
    g.fillStyle = '#ffffff';
    g.font = font(20, 600);
    g.fillText('Sample Studio', 76, 55);
    const nav = ['Overview', 'Projects', 'Reports', 'Team', 'Settings'];
    nav.forEach((label, i) => {
      const y = 120 + i * 52;
      if (i === 0) round(16, y - 10, 208, 40, 8, '#2d3748');
      round(32, y, 20, 20, 5, i === 0 ? '#4f8cff' : '#56627a');
      g.fillStyle = i === 0 ? '#ffffff' : '#a9b4c7';
      g.font = font(16, i === 0 ? 600 : 400);
      g.fillText(label, 66, y + 16);
    });
    // Header
    g.fillStyle = '#1c2430';
    g.font = font(32, 700);
    g.fillText('Overview', 280, 78);
    g.fillStyle = '#6b778c';
    g.font = font(16);
    g.fillText('Sample data for illustration only', 280, 106);
    round(1160, 46, 200, 44, 10, '#4f8cff');
    g.fillStyle = '#ffffff';
    g.font = font(16, 600);
    g.fillText('+  New report', 1205, 74);
    // Stat cards
    const cards = [
      ['Visitors', '12,480', '+8.1%', '#2f9e66'],
      ['Sign-ups', '1,312', '+3.4%', '#2f9e66'],
      ['Avg. session', '4m 12s', '-0.6%', '#d9534f'],
    ];
    cards.forEach(([label, value, delta, col], i) => {
      const x = 280 + i * 365;
      round(x, 140, 340, 130, 14, '#ffffff');
      g.fillStyle = '#6b778c';
      g.font = font(16);
      g.fillText(label, x + 24, 180);
      g.fillStyle = '#1c2430';
      g.font = font(36, 700);
      g.fillText(value, x + 24, 228);
      g.fillStyle = col;
      g.font = font(16, 600);
      g.fillText(delta, x + 24, 254);
    });
    // Chart card
    round(280, 300, 700, 560, 14, '#ffffff');
    g.fillStyle = '#1c2430';
    g.font = font(20, 600);
    g.fillText('Weekly activity', 308, 344);
    const bars = [180, 240, 210, 300, 360, 280, 410];
    const days = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'];
    g.strokeStyle = '#edf0f5';
    g.lineWidth = 1;
    for (let i = 0; i < 5; i++) {
      g.beginPath();
      g.moveTo(308, 400 + i * 100);
      g.lineTo(952, 400 + i * 100);
      g.stroke();
    }
    bars.forEach((v, i) => {
      const x = 340 + i * 88;
      round(x, 800 - v, 48, v, 8, i === 6 ? '#4f8cff' : '#b9cff7');
      g.fillStyle = '#6b778c';
      g.font = font(14);
      g.fillText(days[i], x + 10, 830);
    });
    // Details card
    round(1010, 300, 350, 560, 14, '#ffffff');
    g.fillStyle = '#1c2430';
    g.font = font(20, 600);
    g.fillText('Account', 1038, 344);
    const rows = [
      ['Plan', 'Team'],
      ['Seats', '12 of 20'],
      ['Renews', '1 Jan 2027'],
      ['Account ID', 'SJ-4821-0937-55'],
      ['Licence', 'DEMO-0000-0000'],
    ];
    rows.forEach(([k, v], i) => {
      const y = 396 + i * 62;
      g.fillStyle = '#6b778c';
      g.font = font(15);
      g.fillText(k, 1038, y);
      g.fillStyle = '#1c2430';
      g.font = font(17, 600);
      g.fillText(v, 1038, y + 24);
    });
    round(1038, 740, 294, 48, 10, '#eef3ff');
    g.fillStyle = '#2f6fe0';
    g.font = font(16, 600);
    g.fillText('Upgrade plan', 1132, 770);
    return c;
  }

  // A made-up "desktop" for the overlay tools: wallpaper plus the sample window.
  function sampleDesktop(w, h) {
    const c = document.createElement('canvas');
    c.width = w;
    c.height = h;
    const g = c.getContext('2d');
    const bg = g.createLinearGradient(0, 0, w, h);
    bg.addColorStop(0, '#7f9cf5');
    bg.addColorStop(0.55, '#b794f4');
    bg.addColorStop(1, '#f6ad85');
    g.fillStyle = bg;
    g.fillRect(0, 0, w, h);
    const k = w / 1280;
    const win = sampleCapture(Math.round(1000 * k), Math.round((1000 * k * 900) / 1400));
    const x = Math.round(140 * k);
    const y = Math.round(70 * k);
    g.save();
    g.shadowColor = 'rgba(0,0,0,0.35)';
    g.shadowBlur = 40 * k;
    g.shadowOffsetY = 12 * k;
    g.beginPath();
    g.roundRect(x, y, win.width, win.height, 12 * k);
    g.fillStyle = '#ffffff';
    g.fill();
    g.restore();
    g.save();
    g.beginPath();
    g.roundRect(x, y, win.width, win.height, 12 * k);
    g.clip();
    g.drawImage(win, x, y);
    g.restore();
    return c;
  }

  function rgbaUrl(canvas) {
    const data = canvas.getContext('2d').getImageData(0, 0, canvas.width, canvas.height).data;
    return URL.createObjectURL(new Blob([data]));
  }

  // ---- Sample state -----------------------------------------------------------
  const hotkeys = [
    ['capture_region', 'Alt+Shift+1'],
    ['capture_window', 'Alt+Shift+2'],
    ['capture_screen', 'Alt+Shift+3'],
    ['capture_all_screens', 'Alt+Shift+4'],
    ['scrolling_capture', 'Alt+Shift+5'],
    ['ocr', 'Alt+Shift+O'],
    ['color_picker', 'Alt+Shift+C'],
    ['ruler', 'Alt+Shift+R'],
    ['pin_last', 'Alt+Shift+P'],
    ['open_last', null],
    ['open_history', null],
  ].map(([action, accelerator]) => ({ action, accelerator, delay_secs: 0, freeze: null, after_capture: null }));

  const settings = {
    version: 1,
    general: { launch_at_login: false, show_tray_icon: true, theme, language: 'en' },
    capture: {
      freeze: true,
      pause_media: true,
      multi_capture: false,
      gap_fill: 'black',
      multi_layout: 'keep_positions',
      stack_padding: 8,
      show_cursor: false,
      magnifier_zoom: 8,
      screen_confirm: false,
      color_format: 'hex',
    },
    hotkeys,
    output: {
      default_action: 'open_editor',
      copy_to_clipboard: true,
      save_to_file: true,
      save_folder: '~/Pictures/SnapJaw',
      filename_pattern: '{app}_{stamp}_{rand}',
      format: 'png',
      png_level: 6,
      jpeg_quality: 85,
      resolution: 'native',
    },
    history: { enabled: true, location: null, max_age_days: 30, max_size_mb: 2048 },
  };

  const IMG = { w: 1400, h: 900 };
  const doc = {
    version: 1,
    width: IMG.w,
    height: IMG.h,
    scale: 2,
    crop: null,
    background: null,
    padding: 0,
    shapes: [
      { id: 'h1', kind: 'highlighter', color: '#ffc53d', width: 30, points: [{ x: 300, y: 336 }, { x: 470, y: 336 }] },
      { id: 'r1', kind: 'rect', box: { x: 264, y: 128, width: 372, height: 154 }, color: '#46a758', width: 5, fill: false },
      { id: 'a1', kind: 'arrow', a: { x: 760, y: 560 }, b: { x: 620, y: 290 }, color: '#e5484d', width: 7, head: 'fat' },
      { id: 't1', kind: 'text', box: { x: 600, y: 572, width: 330, height: 40 }, text: 'Best week so far!', color: '#e5484d', fontSize: 32 },
      { id: 'b1', kind: 'blur', box: { x: 1030, y: 568, width: 300, height: 104 }, mode: 'pixelate', block: 12 },
      { id: 's1', kind: 'step', at: { x: 1095, y: 108 }, color: '#0090ff', radius: 22, tail: { x: 1162, y: 72 } },
      { id: 's2', kind: 'step', at: { x: 820, y: 360 }, color: '#0090ff', radius: 22, tail: { x: 866, y: 400 } },
    ],
  };

  let editorImage = null;
  let desktop = null;

  const handlers = {
    get_settings: () => settings,
    hotkey_status: () => Object.fromEntries(hotkeys.map((b) => [b.action, b.accelerator ? { status: 'registered' } : { status: 'unbound' }])),
    hotkey_check: () => [],
    default_hotkeys: () => hotkeys,
    filename_preview: (a) => `SnapJaw_291126102405_482913.${a.format === 'jpeg' ? 'jpg' : a.format}`,
    permissions_status: () => ({ required: true, screenRecording: true, accessibility: true }),
    history_location: () => ({ path: '~/Library/Application Support/SnapJaw/history', isDefault: true }),
    history_stats: () => ({ count: 0, bytes: 0 }),
    editor_init: () => {
      editorImage ??= rgbaUrl(sampleCapture(IMG.w, IMG.h));
      return {
        width: IMG.w,
        height: IMG.h,
        imageUrl: editorImage,
        historyId: null,
        annotations: JSON.stringify(doc),
        notes: '',
        saved: true,
        scale: 2,
        parts: [],
      };
    },
    ocr_status: () => ({ available: true, message: null }),
    overlay_init: () => {
      const dpr = window.devicePixelRatio;
      const iw = Math.round(innerWidth * dpr);
      const ih = Math.round(innerHeight * dpr);
      desktop ??= rgbaUrl(sampleDesktop(iw, ih));
      return {
        sessionId: 1,
        mode: 'color_picker',
        monitorId: 1,
        bounds: { id: 1, x: 0, y: 0, width: innerWidth, height: innerHeight },
        imageWidth: iw,
        imageHeight: ih,
        units: 'points',
        frameUrl: desktop,
        windows: [],
        monitors: [{ id: 1, x: 0, y: 0, width: innerWidth, height: innerHeight }],
        multi: false,
        magnifierZoom: 8,
        colorFormat: 'hex',
        scrolling: false,
      };
    },
  };

  // ---- Minimal stand-in for window.__TAURI_INTERNALS__ ----------------------
  const callbacks = new Map();
  let nextId = 1;
  const label = scene === 'picker' ? 'overlay-1' : scene;
  window.__TAURI_INTERNALS__ = {
    metadata: { currentWindow: { label }, currentWebview: { windowLabel: label, label } },
    plugins: {},
    transformCallback(cb, once) {
      const id = nextId++;
      callbacks.set(id, (data) => {
        if (once) callbacks.delete(id);
        return cb?.(data);
      });
      return id;
    },
    unregisterCallback: (id) => callbacks.delete(id),
    runCallback: (id, data) => callbacks.get(id)?.(data),
    callbacks,
    convertFileSrc: (p) => p,
    async invoke(cmd, args) {
      if (cmd.startsWith('plugin:event|')) return cmd === 'plugin:event|listen' ? args.handler : null;
      if (cmd.startsWith('plugin:')) return null;
      const h = handlers[cmd];
      return h ? h(args ?? {}) : null;
    },
  };
  window.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener() {} };

  // Synthetic pointers cannot be captured; the overlay only needs the events.
  Element.prototype.setPointerCapture = function () {};

  // ---- Scene set-up after the page mounted -------------------------------------
  window.addEventListener('load', () => {
    if (scene === 'settings') {
      const pick = () => {
        const tab = document.getElementById(`tab-${q.get('tab') ?? 'hotkeys'}`);
        if (tab) tab.click();
        else setTimeout(pick, 50);
      };
      pick();
    }
    if (scene === 'editor') {
      // Hide the side panel (its notes mention History, which is not shipped yet).
      const hide = () => {
        const b = document.querySelector('button[aria-label="Show or hide the side panel"]');
        if (b) b.click();
        else setTimeout(hide, 50);
      };
      hide();
    }
    if (scene === 'picker') {
      setTimeout(() => {
        const ui = document.querySelector('canvas.ui');
        // The top-left corner of the tallest bar.
        const x = Math.round(innerWidth * 0.5953);
        const y = Math.round(innerHeight * 0.4925);
        ui?.dispatchEvent(new PointerEvent('pointermove', { clientX: x, clientY: y, bubbles: true }));
      }, 600);
    }
  });
})();
