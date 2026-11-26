#!/usr/bin/env bash
# Build a SnapJaw.app for local testing on macOS (debug by default, release with
# --release) and sign it with a stable identity, so macOS keeps Screen Recording
# permission across rebuilds.
#
# Signing identity: $SNAPJAW_SIGN_IDENTITY, else "SnapJaw Local Dev" if that
# certificate exists in the keychain, else ad-hoc ("-"). Ad-hoc builds lose the
# permission on every rebuild.
#
# Usage: scripts/dev-bundle.sh [--release] [--open]
set -euo pipefail

release=0
open_app=0
for arg in "$@"; do
  case "$arg" in
    --release) release=1 ;;
    --open) open_app=1 ;;
    *) echo "usage: scripts/dev-bundle.sh [--release] [--open]" >&2; exit 2 ;;
  esac
done

cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$PATH"

identity="${SNAPJAW_SIGN_IDENTITY:-}"
if [[ -z "$identity" ]]; then
  if security find-identity -p codesigning 2>/dev/null | grep -q '"SnapJaw Local Dev"'; then
    identity="SnapJaw Local Dev"
  else
    identity="-"
    echo "note: 'SnapJaw Local Dev' certificate not found; signing ad-hoc (permission resets on rebuild)" >&2
  fi
fi

pnpm build
if [[ "$release" == 1 ]]; then
  pnpm tauri build --bundles app
  app="target/release/bundle/macos/SnapJaw.app"
else
  pnpm tauri build --debug --bundles app
  app="target/debug/bundle/macos/SnapJaw.app"
fi

codesign --force --deep --sign "$identity" --identifier org.snapjaw.desktop "$app"
codesign --verify --deep "$app"
echo "signed $app with: $identity"

if [[ "$open_app" == 1 ]]; then
  osascript -e 'tell application "SnapJaw" to quit' >/dev/null 2>&1 || true
  sleep 1
  open "$app"
fi
