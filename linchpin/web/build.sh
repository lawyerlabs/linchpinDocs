#!/usr/bin/env bash
# Build only the browser (PWA) app. Desktop and CLI apps are not built here.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"

if ! command -v trunk >/dev/null 2>&1; then
  echo "error: trunk not found on PATH. Install trunk (https://trunk.rs) and retry." >&2
  exit 1
fi

if ! command -v rustup >/dev/null 2>&1; then
  echo "error: rustup not found on PATH; cannot check for the wasm32-unknown-unknown target." >&2
  exit 1
fi

if ! rustup target list --installed 2>/dev/null | grep -qx 'wasm32-unknown-unknown'; then
  echo "error: wasm32-unknown-unknown target is not installed. Run: rustup target add wasm32-unknown-unknown" >&2
  exit 1
fi

cd "$ROOT/apps/wordcraft-web"
trunk build --release

DIST="$ROOT/dist/web"
shopt -s nullglob
wasm_files=("$DIST"/*.wasm)
if [ "${#wasm_files[@]}" -eq 0 ]; then
  echo "error: no .wasm file found in $DIST after trunk build." >&2
  exit 1
fi

for wasm in "${wasm_files[@]}"; do
  raw=$(stat -c%s "$wasm")
  gz=$(gzip -c "$wasm" | wc -c)
  echo "$wasm: raw ${raw} bytes, gzip ${gz} bytes"
done
