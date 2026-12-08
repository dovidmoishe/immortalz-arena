#!/bin/bash
# Build the browser package into web/: web/pkg (wasm + JS bindings) and web/assets.
# Needs: rustup target wasm32-unknown-unknown, wasm-bindgen-cli 0.2.130 (matches Cargo.lock).
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --locked --release --target wasm32-unknown-unknown
wasm-bindgen --target web --no-typescript --remove-name-section --out-dir web/pkg \
  target/wasm32-unknown-unknown/release/ember_rift.wasm
if command -v wasm-opt >/dev/null; then
  wasm-opt -Os --enable-bulk-memory --enable-nontrapping-float-to-int -o web/pkg/ember_rift_bg.wasm web/pkg/ember_rift_bg.wasm
fi
gzip -9 -k -f web/pkg/ember_rift_bg.wasm
rm -rf web/assets
mkdir -p web/assets
cp -R assets/arena assets/audio assets/characters assets/animations web/assets/
du -sh web/pkg/*.wasm web/pkg/*.gz web/assets
