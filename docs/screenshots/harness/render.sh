#!/usr/bin/env bash
# Render the README screenshots from SnapJaw's own built UI in headless Chrome,
# with Tauri's IPC mocked by mock.js and a sample image drawn by code.
# Never captures the real screen. Dev-only: not part of the app bundle.
#
#   pnpm build && docs/screenshots/harness/render.sh
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../../.." && pwd)"
OUT="$ROOT/docs/screenshots"
CHROME="${CHROME:-/Applications/Google Chrome.app/Contents/MacOS/Google Chrome}"
PORT="${PORT:-47123}"

[ -f "$ROOT/ui/dist/editor.html" ] || { echo "run 'pnpm build' first" >&2; exit 1; }
[ -x "$CHROME" ] || { echo "Chrome not found at $CHROME (set CHROME=...)" >&2; exit 1; }

SITE="$(mktemp -d)"
PROFILE="$(mktemp -d)"
cleanup() { [ -n "${SERVER:-}" ] && kill "$SERVER" 2>/dev/null; rm -rf "$SITE" "$PROFILE"; }
trap cleanup EXIT

cp -R "$ROOT/ui/dist/." "$SITE/"
cp "$ROOT/docs/screenshots/harness/mock.js" "$SITE/mock.js"
# Load the mock before the page's module script.
for f in "$SITE"/*.html; do
  sed -i '' 's#<head>#<head><script src="/mock.js"></script>#' "$f"
done

python3 -m http.server "$PORT" --bind 127.0.0.1 --directory "$SITE" >/dev/null 2>&1 &
SERVER=$!
sleep 1

# shot <name> <page> <query> <width> <height> [scale]
shot() {
  "$CHROME" --headless=new --disable-gpu --hide-scrollbars --no-first-run \
    --user-data-dir="$PROFILE" --force-device-scale-factor="${6:-2}" \
    --window-size="$4,$5" --virtual-time-budget=4000 \
    --screenshot="$OUT/$1.png" "http://127.0.0.1:$PORT/$2.html?$3" >/dev/null 2>&1
  echo "$OUT/$1.png"
}

shot editor          editor   "scene=editor&theme=light"                 1100 760
shot editor-dark     editor   "scene=editor&theme=dark"                  1100 760
shot settings-hotkeys settings "scene=settings&theme=light&tab=hotkeys"  1040 660
shot settings-output settings "scene=settings&theme=light&tab=output"    860 660
# 1.5x keeps the wallpaper gradient under 400 KB.
shot color-picker    overlay  "scene=picker&theme=light"                 1280 800 1.5

ls -l "$OUT"/*.png
