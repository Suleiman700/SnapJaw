#!/usr/bin/env bash
# One-time: create a self-signed "SnapJaw Local Dev" code-signing certificate in the
# login keychain, so local test builds keep macOS Screen Recording permission across
# rebuilds (used by scripts/dev-bundle.sh). The certificate never leaves this Mac.
# Remove it later in Keychain Access (search "SnapJaw Local Dev") if no longer needed.
set -euo pipefail

name="SnapJaw Local Dev"
if security find-identity -p codesigning 2>/dev/null | grep -q "\"$name\""; then
  echo "'$name' already exists; nothing to do."
  exit 0
fi

dir="$(mktemp -d)"
trap 'rm -rf "$dir"' EXIT
# Transport password for the temporary .p12 only; the file is deleted on exit.
pass="snapjaw-import"

openssl req -x509 -newkey rsa:2048 -nodes \
  -keyout "$dir/key.pem" -out "$dir/cert.pem" -days 3650 \
  -subj "/CN=$name" \
  -addext "extendedKeyUsage=critical,codeSigning" \
  -addext "keyUsage=critical,digitalSignature" \
  -addext "basicConstraints=critical,CA:false" 2>/dev/null

openssl pkcs12 -export -legacy \
  -inkey "$dir/key.pem" -in "$dir/cert.pem" \
  -out "$dir/cert.p12" -passout "pass:$pass"

security import "$dir/cert.p12" \
  -k "$HOME/Library/Keychains/login.keychain-db" \
  -P "$pass" -T /usr/bin/codesign

security find-identity -p codesigning | grep "\"$name\""
echo "Created '$name'. Now run: scripts/dev-bundle.sh --open"
