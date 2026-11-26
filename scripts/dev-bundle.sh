#!/usr/bin/env bash
# Build a debug SnapJaw.app for local testing on macOS and sign it with a stable
# identity, so macOS keeps Screen Recording permission across rebuilds.
#
# Signing identity: $SNAPJAW_SIGN_IDENTITY, else "SnapJaw Local Dev" if that
# certificate exists in the keychain, else ad-hoc ("-"). Ad-hoc builds lose the
# permission on every rebuild.
#
# Usage: scripts/dev-bundle.sh [--open]
set -euo pipefail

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
pnpm tauri build --debug --bundles app

app="target/debug/bundle/macos/SnapJaw.app"
codesign --force --deep --sign "$identity" --identifier org.snapjaw.desktop "$app"
codesign --verify --deep "$app"
echo "signed $app with: $identity"

if [[ "${1:-}" == "--open" ]]; then
  osascript -e 'tell application "SnapJaw" to quit' >/dev/null 2>&1 || true
  sleep 1
  open "$app"
fi
