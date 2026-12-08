#!/usr/bin/env bash
# Builds the web version into dist/. Needs the wasm32-unknown-unknown Rust target.
set -euo pipefail
cd "$(dirname "$0")/.."

# wasm-bindgen's command-line tool must match the library version in Cargo.lock exactly.
version=$(cargo pkgid wasm-bindgen | sed 's/.*@//')
if [[ "$(wasm-bindgen --version 2>/dev/null || true)" != "wasm-bindgen $version" ]]; then
  cargo install wasm-bindgen-cli --version "$version" --locked
fi

cargo build --release --lib --target wasm32-unknown-unknown
rm -rf dist
mkdir -p dist
wasm-bindgen --target web --no-typescript --out-dir dist/pkg \
  target/wasm32-unknown-unknown/release/pc_pressure.wasm
cp web/index.html dist/
