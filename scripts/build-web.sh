#!/usr/bin/env bash
# Builds the browser preview of a block into previews/<block>-web/www.
# Needs: rustup target add wasm32-unknown-unknown, wasm-bindgen-cli matching
# the wasm-bindgen version in Cargo.lock, and Node (to read cargo metadata).
set -euo pipefail
cd "$(dirname "$0")/.."
crate="${1:-settings-window-web}"
mode="${2:-release}"
flag=$([ "$mode" = release ] && echo --release || true)
# GPUI's render tree needs a larger stack than wasm-ld's 1 MiB default.
CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-target}"
cargo rustc -p "$crate" --lib --target wasm32-unknown-unknown $flag -- -C link-arg=-zstack-size=8388608
wasm-bindgen "$CARGO_TARGET_DIR/wasm32-unknown-unknown/$mode/${crate//-/_}.wasm" \
  --out-dir "previews/$crate/www/pkg" --target web --no-typescript

# The browser fetches icons at runtime: copy them from the pinned gpui-kit-assets crate.
icons=$(cargo metadata --format-version 1 | node -e '
  const m = JSON.parse(require("fs").readFileSync(0, "utf8"));
  const p = m.packages.find(p => p.name === "gpui-kit-assets");
  console.log(require("path").join(require("path").dirname(p.manifest_path), "assets", "icons"));')
rm -rf "previews/$crate/www/assets"
mkdir -p "previews/$crate/www/assets"
cp -r "$icons" "previews/$crate/www/assets/icons"
echo "Serve it: node scripts/serve.mjs previews/$crate/www"
