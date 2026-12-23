#!/usr/bin/env bash
# Build the editor for the Linchpin PWA and put the files to publish in one folder.
#
# Usage: CRAFT_I18N_DIR=<craft-i18n checkout> linchpin/web/bundle.sh [output-folder]
#        (default output: dist/linchpin-editor)
#
# Needs trunk, the wasm32-unknown-unknown target, python3 and node. The checkout must be at the
# commit in craft-i18n.rev; it brings the English spelling and hyphenation data.
#
# The same commit gives the same files: nothing about the computer that built them goes in (its
# folder names are replaced), and the copies are compressed without names or dates.
set -euo pipefail

# Real folder names (-P): Cargo writes those, and the flags below must match them.
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd -P)"
ROOT="$(cd "$HERE/../.." && pwd -P)"
OUT="${1:-$ROOT/dist/linchpin-editor}"

fail() { echo "error: $*" >&2; exit 1; }
for tool in trunk rustup python3 node git; do
  command -v "$tool" >/dev/null || fail "$tool is not installed"
done
rustup target list --installed | grep -qx 'wasm32-unknown-unknown' || fail "run: rustup target add wasm32-unknown-unknown"

# The language data: exactly the pinned commit, with no local change.
[[ -n "${CRAFT_I18N_DIR:-}" ]] || fail "set CRAFT_I18N_DIR to a craft-i18n checkout at $(cat "$ROOT/craft-i18n.rev")"
CRAFT_I18N_DIR="$(cd "$CRAFT_I18N_DIR" && pwd)"
want="$(tr -d '[:space:]' <"$ROOT/craft-i18n.rev")"
have="$(git -C "$CRAFT_I18N_DIR" rev-parse HEAD)"
[[ "$have" == "$want" ]] || fail "craft-i18n is at $have, not $want"
[[ -z "$(git -C "$CRAFT_I18N_DIR" status --porcelain)" ]] || fail "craft-i18n has local changes"

commit="$(git -C "$ROOT" rev-parse HEAD)"
if [[ -n "$(git -C "$ROOT" status --porcelain --untracked-files=no)" ]]; then
  [[ "${ALLOW_DIRTY:-}" == 1 ]] || fail "commit your changes first (ALLOW_DIRTY=1 builds a bundle that is not for release)"
  commit="$commit-dirty"
fi

export CRAFT_I18N_DIR CRAFT_I18N_REQUIRED=1 CRAFT_PROOF_EMBED=en WORDCRAFT_BUILD_SHA="$commit"
# A build of our own: an exported optional input would change the files.
unset CRAFT_FONTS_DIR CRAFT_FONTS_REQUIRED
CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$ROOT/target}"
mkdir -p "$CARGO_TARGET_DIR"
CARGO_TARGET_DIR="$(cd "$CARGO_TARGET_DIR" && pwd -P)"
export CARGO_TARGET_DIR
# Unit separators (0x1f) between flags, so a folder name may hold a space.
sep=$'\x1f'
flags="--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo"
flags+="${sep}--remap-path-prefix=$CARGO_TARGET_DIR=/target"
flags+="${sep}--remap-path-prefix=$ROOT=/linchpin-editor"
flags+="${sep}--remap-path-prefix=$(rustc --print sysroot)=/rust"
export CARGO_ENCODED_RUSTFLAGS="$flags"

SITE="$CARGO_TARGET_DIR/linchpin-editor-site"
(cd "$ROOT/apps/wordcraft-web" && trunk build --release --dist "$SITE")

python3 "$HERE/bundle.py" --root "$ROOT" --site "$SITE" --i18n "$CRAFT_I18N_DIR" --commit "$commit" --out "$OUT"
